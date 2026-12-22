//! The Bitbucket Cloud REST API (2.0): the signed-in user, pull requests with their diff,
//! commits, participants, build statuses and comments, and acting on them. Signed in with an
//! Atlassian API token and the account's email (HTTP Basic), as Bitbucket requires.

use std::collections::HashMap;

use reqwest::{Client, Method, RequestBuilder, Response, StatusCode};
use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::error::{HostingError, Result};
use crate::github::{
    Check, CheckState, Comment, MergeMethod, MergeRequest, NewPull, NewReviewComment, PullCommit,
    PullDetail, PullFile, PullState, PullSummary, Review, ReviewComment, ReviewEvent, User, http,
    network, sort_checks,
};
use crate::patch;
use crate::service::enc;
use crate::time::parse_time;

const MAX_PAGES: usize = 30;

fn api(msg: impl std::fmt::Display) -> HostingError {
    HostingError::Api(format!("Bitbucket: {msg}"))
}

// ---- Bitbucket's shapes

#[derive(Deserialize, Default)]
struct RawUser {
    #[serde(default)]
    username: Option<String>,
    #[serde(default)]
    nickname: Option<String>,
    #[serde(default)]
    display_name: Option<String>,
}

impl RawUser {
    fn login(&self) -> String {
        self.username
            .clone()
            .or_else(|| self.nickname.clone())
            .or_else(|| self.display_name.clone())
            .unwrap_or_default()
    }
}

#[derive(Deserialize)]
struct RawName {
    name: String,
}

#[derive(Deserialize)]
struct RawHash {
    hash: String,
}

#[derive(Deserialize)]
struct RawFullName {
    full_name: String,
}

#[derive(Deserialize)]
struct RawEnd {
    branch: RawName,
    commit: Option<RawHash>,
    repository: Option<RawFullName>,
}

#[derive(Deserialize)]
struct RawHref {
    href: String,
}

#[derive(Deserialize)]
struct RawLinks {
    html: Option<RawHref>,
}

#[derive(Deserialize)]
struct RawParticipant {
    user: Option<RawUser>,
    #[serde(default)]
    role: String,
    #[serde(default)]
    approved: bool,
    state: Option<String>,
    participated_on: Option<String>,
}

#[derive(Deserialize)]
struct RawPr {
    id: u64,
    title: String,
    state: String,
    #[serde(default)]
    draft: bool,
    author: Option<RawUser>,
    created_on: String,
    updated_on: String,
    source: RawEnd,
    destination: RawEnd,
    links: RawLinks,
    // Only in the single pull request.
    description: Option<String>,
    #[serde(default)]
    participants: Vec<RawParticipant>,
    #[serde(default)]
    reviewers: Vec<RawUser>,
}

impl RawPr {
    fn summary(&self) -> PullSummary {
        PullSummary {
            number: self.id,
            title: self.title.clone(),
            state: match self.state.as_str() {
                "OPEN" => "open",
                "MERGED" => "merged",
                _ => "closed",
            }
            .into(),
            draft: self.draft,
            author: self.author.as_ref().map(RawUser::login).unwrap_or_default(),
            created: parse_time(&self.created_on),
            updated: parse_time(&self.updated_on),
            head_ref: self.source.branch.name.clone(),
            head_repo: self.source.repository.as_ref().map(|r| r.full_name.clone()),
            head_sha: self
                .source
                .commit
                .as_ref()
                .map(|c| c.hash.clone())
                .unwrap_or_default(),
            base_ref: self.destination.branch.name.clone(),
            url: self
                .links
                .html
                .as_ref()
                .map(|h| h.href.clone())
                .unwrap_or_default(),
            labels: Vec::new(),
            reviewers: self
                .participants
                .iter()
                .filter(|p| p.role == "REVIEWER" && !p.approved && p.state.is_none())
                .filter_map(|p| p.user.as_ref().map(RawUser::login))
                .chain(self.reviewers.iter().map(RawUser::login))
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .collect(),
        }
    }
}

#[derive(Deserialize)]
struct Page<T> {
    values: Vec<T>,
    next: Option<String>,
}

#[derive(Deserialize)]
struct RawPath {
    path: String,
}

#[derive(Deserialize)]
struct RawDiffStat {
    status: String,
    #[serde(default)]
    lines_added: u64,
    #[serde(default)]
    lines_removed: u64,
    old: Option<RawPath>,
    new: Option<RawPath>,
}

#[derive(Deserialize)]
struct RawCommitAuthor {
    raw: Option<String>,
    user: Option<RawUser>,
}

#[derive(Deserialize)]
struct RawCommit {
    hash: String,
    #[serde(default)]
    message: String,
    author: Option<RawCommitAuthor>,
    date: Option<String>,
}

#[derive(Deserialize)]
struct RawStatus {
    key: Option<String>,
    name: Option<String>,
    state: String,
    url: Option<String>,
    description: Option<String>,
}

#[derive(Deserialize)]
struct RawContent {
    #[serde(default)]
    raw: String,
}

#[derive(Deserialize)]
struct RawInline {
    path: String,
    from: Option<u64>,
    to: Option<u64>,
    #[serde(default)]
    outdated: bool,
}

#[derive(Deserialize)]
struct RawParent {
    id: u64,
}

#[derive(Deserialize)]
struct RawComment {
    id: u64,
    content: RawContent,
    user: Option<RawUser>,
    created_on: String,
    inline: Option<RawInline>,
    parent: Option<RawParent>,
    #[serde(default)]
    deleted: bool,
    links: RawLinks,
}

#[derive(Deserialize)]
struct RawError {
    error: Option<RawErrorInner>,
}

#[derive(Deserialize)]
struct RawErrorInner {
    message: Option<String>,
}

fn status_state(state: &str) -> CheckState {
    match state {
        "SUCCESSFUL" => CheckState::Success,
        "FAILED" => CheckState::Failure,
        "STOPPED" => CheckState::Neutral,
        _ => CheckState::Pending,
    }
}

fn file_status(s: &str) -> &'static str {
    match s {
        "added" => "added",
        "removed" => "removed",
        "renamed" => "renamed",
        _ => "modified",
    }
}

/// The first comment of the thread `id` is in (following replies up).
fn root_of(id: u64, parents: &HashMap<u64, u64>) -> u64 {
    let mut at = id;
    for _ in 0..1000 {
        match parents.get(&at) {
            Some(&p) => at = p,
            None => break,
        }
    }
    at
}

// ---- Client

pub struct Bitbucket {
    http: Client,
    api: String,
    token: String,
    /// The Atlassian account's email (Basic auth); without it the token is sent as a bearer
    /// token (repository and workspace access tokens).
    email: Option<String>,
}

impl Bitbucket {
    pub fn new(api: &str, token: &str, email: Option<&str>) -> Result<Self> {
        let token = token.trim();
        if token.is_empty() {
            return Err(HostingError::Auth("Bitbucket"));
        }
        Ok(Self {
            http: http()?,
            api: api.trim_end_matches('/').to_owned(),
            token: token.to_owned(),
            email: email
                .map(str::trim)
                .filter(|e| !e.is_empty())
                .map(str::to_owned),
        })
    }

    fn request_url(&self, method: Method, url: &str) -> RequestBuilder {
        let req = self.http.request(method, url);
        match &self.email {
            Some(e) => req.basic_auth(e, Some(&self.token)),
            None => req.bearer_auth(&self.token),
        }
    }

    fn request(&self, method: Method, path: &str) -> RequestBuilder {
        self.request_url(method, &format!("{}{path}", self.api))
    }

    async fn send(&self, req: RequestBuilder) -> Result<Response> {
        let resp = req.send().await.map_err(network)?;
        let status = resp.status();
        if status.is_success() {
            return Ok(resp);
        }
        let message = resp
            .json::<RawError>()
            .await
            .ok()
            .and_then(|e| e.error.and_then(|e| e.message))
            .unwrap_or_else(|| status.to_string());
        Err(match status {
            StatusCode::UNAUTHORIZED => HostingError::Auth("Bitbucket"),
            StatusCode::TOO_MANY_REQUESTS => HostingError::RateLimited("Bitbucket"),
            StatusCode::NOT_FOUND => HostingError::NotFound(
                "Not found on Bitbucket, or the signed-in account has no access to it.".into(),
            ),
            _ => api(message),
        })
    }

    async fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T> {
        self.send(self.request(Method::GET, path))
            .await?
            .json()
            .await
            .map_err(|e| api(format!("unexpected answer: {e}")))
    }

    async fn send_json<T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        body: &serde_json::Value,
    ) -> Result<T> {
        self.send(self.request(method, path).json(body))
            .await?
            .json()
            .await
            .map_err(|e| api(format!("unexpected answer: {e}")))
    }

    /// Every page of a list, following Bitbucket's `next` links.
    async fn get_all<T: DeserializeOwned>(&self, path: &str) -> Result<Vec<T>> {
        let mut out = Vec::new();
        let mut url = format!("{}{path}", self.api);
        for _ in 0..MAX_PAGES {
            let page: Page<T> = self
                .send(self.request_url(Method::GET, &url))
                .await?
                .json()
                .await
                .map_err(|e| api(format!("unexpected answer: {e}")))?;
            out.extend(page.values);
            // Only follow links to the same API.
            match page.next {
                Some(n) if n.starts_with(&self.api) => url = n,
                _ => break,
            }
        }
        Ok(out)
    }

    fn repo(owner: &str, repo: &str) -> String {
        format!("/repositories/{}/{}", enc(owner), enc(repo))
    }

    fn pr(owner: &str, repo: &str, number: u64) -> String {
        format!("{}/pullrequests/{number}", Self::repo(owner, repo))
    }

    pub async fn user(&self) -> Result<User> {
        let u: RawUser = self.get("/user").await?;
        Ok(User {
            login: u.login(),
            name: u.display_name.filter(|n| !n.is_empty()),
        })
    }

    /// One page (50) of pull requests, most recently updated first. Closed includes merged,
    /// declined and superseded ones.
    pub async fn pulls(
        &self,
        owner: &str,
        repo: &str,
        state: PullState,
        page: u32,
    ) -> Result<Vec<PullSummary>> {
        let states = match state {
            PullState::Open => "state=OPEN",
            PullState::Closed => "state=MERGED&state=DECLINED&state=SUPERSEDED",
            PullState::All => "state=OPEN&state=MERGED&state=DECLINED&state=SUPERSEDED",
        };
        let p: Page<RawPr> = self
            .get(&format!(
                "{}/pullrequests?{states}&sort=-updated_on&pagelen=50&page={page}",
                Self::repo(owner, repo)
            ))
            .await?;
        Ok(p.values.iter().map(RawPr::summary).collect())
    }

    async fn raw_pr(&self, owner: &str, repo: &str, number: u64) -> Result<RawPr> {
        self.get(&Self::pr(owner, repo, number)).await
    }

    /// Counts and mergeability aren't in Bitbucket's answer: counts are filled in from the
    /// files and commits (see the app's pull request view).
    pub async fn pull(&self, owner: &str, repo: &str, number: u64) -> Result<PullDetail> {
        let r = self.raw_pr(owner, repo, number).await?;
        Ok(PullDetail {
            summary: r.summary(),
            body: r.description.unwrap_or_default(),
            additions: 0,
            deletions: 0,
            changed_files: 0,
            commits: 0,
            mergeable: None,
        })
    }

    /// The files from the diffstat, each with its hunks from the pull request's diff.
    pub async fn pull_files(&self, owner: &str, repo: &str, number: u64) -> Result<Vec<PullFile>> {
        let pr = Self::pr(owner, repo, number);
        let stats: Vec<RawDiffStat> = self.get_all(&format!("{pr}/diffstat?pagelen=100")).await?;
        let diff = self
            .send(self.request(Method::GET, &format!("{pr}/diff")))
            .await?
            .text()
            .await
            .map_err(|e| api(format!("unexpected answer: {e}")))?;
        let mut hunks = patch::split(&diff);
        Ok(stats
            .into_iter()
            .map(|s| {
                let path = s
                    .new
                    .as_ref()
                    .or(s.old.as_ref())
                    .map(|p| p.path.clone())
                    .unwrap_or_default();
                let status = file_status(&s.status);
                PullFile {
                    previous_path: (status == "renamed")
                        .then(|| s.old.map(|p| p.path))
                        .flatten(),
                    status: status.into(),
                    additions: s.lines_added,
                    deletions: s.lines_removed,
                    patch: hunks.remove(&path).filter(|h| !h.is_empty()),
                    path,
                }
            })
            .collect())
    }

    /// Oldest first, as on GitHub.
    pub async fn pull_commits(
        &self,
        owner: &str,
        repo: &str,
        number: u64,
    ) -> Result<Vec<PullCommit>> {
        let raw: Vec<RawCommit> = self
            .get_all(&format!("{}/commits", Self::pr(owner, repo, number)))
            .await?;
        Ok(raw
            .into_iter()
            .rev()
            .map(|c| PullCommit {
                summary: c.message.lines().next().unwrap_or_default().to_owned(),
                author: c
                    .author
                    .map(|a| {
                        a.user
                            .and_then(|u| u.display_name)
                            .or_else(|| {
                                a.raw
                                    .map(|r| r.split(" <").next().unwrap_or_default().to_owned())
                            })
                            .unwrap_or_default()
                    })
                    .unwrap_or_default(),
                time: c.date.as_deref().map(parse_time).unwrap_or(0),
                sha: c.hash,
            })
            .collect())
    }

    /// Participants who approved or asked for changes.
    pub async fn reviews(&self, owner: &str, repo: &str, number: u64) -> Result<Vec<Review>> {
        let r = self.raw_pr(owner, repo, number).await?;
        Ok(r.participants
            .into_iter()
            .filter_map(|p| {
                let state = if p.approved || p.state.as_deref() == Some("approved") {
                    "APPROVED"
                } else if p.state.as_deref() == Some("changes_requested") {
                    "CHANGES_REQUESTED"
                } else {
                    return None;
                };
                Some(Review {
                    author: p.user.as_ref().map(RawUser::login).unwrap_or_default(),
                    state: state.into(),
                    time: p.participated_on.as_deref().map(parse_time).unwrap_or(0),
                })
            })
            .collect())
    }

    /// Build statuses of a commit (Pipelines and other CI).
    pub async fn checks(&self, owner: &str, repo: &str, sha: &str) -> Result<Vec<Check>> {
        let raw: Vec<RawStatus> = self
            .get_all(&format!(
                "{}/commit/{}/statuses?pagelen=100",
                Self::repo(owner, repo),
                enc(sha)
            ))
            .await?;
        let mut out: Vec<Check> = raw
            .into_iter()
            .map(|s| Check {
                name: s.name.or(s.key).unwrap_or_default(),
                state: status_state(&s.state),
                detail: s.description.filter(|d| !d.is_empty()),
                url: s.url,
            })
            .collect();
        sort_checks(&mut out);
        Ok(out)
    }

    async fn raw_comments(&self, owner: &str, repo: &str, number: u64) -> Result<Vec<RawComment>> {
        self.get_all(&format!(
            "{}/comments?pagelen=100",
            Self::pr(owner, repo, number)
        ))
        .await
    }

    fn comment(c: RawComment) -> Comment {
        Comment {
            id: c.id,
            author: c.user.as_ref().map(RawUser::login).unwrap_or_default(),
            body: c.content.raw,
            time: parse_time(&c.created_on),
            url: c.links.html.map(|h| h.href).unwrap_or_default(),
        }
    }

    fn line_comment(c: RawComment, thread: u64) -> ReviewComment {
        let inline = c.inline.as_ref();
        let (line, side) = match inline.map(|i| (i.to, i.from)) {
            Some((Some(l), _)) => (Some(l), "RIGHT"),
            Some((None, Some(l))) => (Some(l), "LEFT"),
            _ => (None, "RIGHT"),
        };
        let outdated = inline.is_some_and(|i| i.outdated);
        ReviewComment {
            id: c.id,
            author: c.user.as_ref().map(RawUser::login).unwrap_or_default(),
            path: inline.map(|i| i.path.clone()).unwrap_or_default(),
            line: if outdated { None } else { line },
            original_line: line,
            side: side.into(),
            thread: thread.to_string(),
            body: c.content.raw,
            time: parse_time(&c.created_on),
            url: c.links.html.map(|h| h.href).unwrap_or_default(),
        }
    }

    /// Comments that are in no thread on a line, oldest first.
    pub async fn comments(&self, owner: &str, repo: &str, number: u64) -> Result<Vec<Comment>> {
        let raw = self.raw_comments(owner, repo, number).await?;
        let parents: HashMap<u64, u64> = raw
            .iter()
            .filter_map(|c| c.parent.as_ref().map(|p| (c.id, p.id)))
            .collect();
        let inline: std::collections::HashSet<u64> = raw
            .iter()
            .filter(|c| c.inline.is_some())
            .map(|c| c.id)
            .collect();
        let mut out: Vec<Comment> = raw
            .into_iter()
            .filter(|c| !c.deleted && c.inline.is_none())
            .filter(|c| !inline.contains(&root_of(c.id, &parents)))
            .map(Self::comment)
            .collect();
        out.sort_by_key(|c| c.time);
        Ok(out)
    }

    /// Comments on lines of the diff, grouped by their thread's first comment.
    pub async fn review_comments(
        &self,
        owner: &str,
        repo: &str,
        number: u64,
    ) -> Result<Vec<ReviewComment>> {
        let raw = self.raw_comments(owner, repo, number).await?;
        let parents: HashMap<u64, u64> = raw
            .iter()
            .filter_map(|c| c.parent.as_ref().map(|p| (c.id, p.id)))
            .collect();
        let inline: std::collections::HashSet<u64> = raw
            .iter()
            .filter(|c| c.inline.is_some())
            .map(|c| c.id)
            .collect();
        let mut out: Vec<ReviewComment> = raw
            .into_iter()
            .filter(|c| !c.deleted)
            .filter_map(|c| {
                let root = root_of(c.id, &parents);
                inline.contains(&root).then(|| Self::line_comment(c, root))
            })
            .collect();
        out.sort_by_key(|c| c.time);
        Ok(out)
    }

    pub async fn add_comment(
        &self,
        owner: &str,
        repo: &str,
        number: u64,
        body: &str,
    ) -> Result<Comment> {
        let c: RawComment = self
            .send_json(
                Method::POST,
                &format!("{}/comments", Self::pr(owner, repo, number)),
                &serde_json::json!({ "content": { "raw": body } }),
            )
            .await?;
        Ok(Self::comment(c))
    }

    pub async fn add_review_comment(
        &self,
        owner: &str,
        repo: &str,
        number: u64,
        _sha: &str,
        new: &NewReviewComment,
    ) -> Result<ReviewComment> {
        let inline = if new.side == "LEFT" {
            serde_json::json!({ "path": new.path, "from": new.line })
        } else {
            serde_json::json!({ "path": new.path, "to": new.line })
        };
        let c: RawComment = self
            .send_json(
                Method::POST,
                &format!("{}/comments", Self::pr(owner, repo, number)),
                &serde_json::json!({ "content": { "raw": new.body }, "inline": inline }),
            )
            .await?;
        let id = c.id;
        Ok(Self::line_comment(c, id))
    }

    /// Answer a thread (`thread` is its first comment's id).
    pub async fn reply_review_comment(
        &self,
        owner: &str,
        repo: &str,
        number: u64,
        thread: &str,
        body: &str,
    ) -> Result<ReviewComment> {
        let parent: u64 = thread
            .parse()
            .map_err(|_| api(format!("not a comment thread: {thread}")))?;
        let c: RawComment = self
            .send_json(
                Method::POST,
                &format!("{}/comments", Self::pr(owner, repo, number)),
                &serde_json::json!({ "content": { "raw": body }, "parent": { "id": parent } }),
            )
            .await?;
        Ok(Self::line_comment(c, parent))
    }

    /// Approve or request changes (the summary, if any, as a comment), or comment.
    pub async fn submit_review(
        &self,
        owner: &str,
        repo: &str,
        number: u64,
        event: ReviewEvent,
        body: &str,
    ) -> Result<()> {
        let pr = Self::pr(owner, repo, number);
        let action = match event {
            ReviewEvent::Approve => Some("approve"),
            ReviewEvent::RequestChanges => Some("request-changes"),
            ReviewEvent::Comment => None,
        };
        if let Some(a) = action {
            self.send(self.request(Method::POST, &format!("{pr}/{a}")))
                .await?;
        }
        if !body.trim().is_empty() {
            self.add_comment(owner, repo, number, body).await?;
        }
        Ok(())
    }

    /// Merge commit or squash (fast-forward depends on the branch history, so it isn't
    /// offered).
    pub async fn merge_methods(&self, _owner: &str, _repo: &str) -> Result<Vec<MergeMethod>> {
        Ok(vec![MergeMethod::Merge, MergeMethod::Squash])
    }

    pub async fn merge_pull(
        &self,
        owner: &str,
        repo: &str,
        number: u64,
        m: &MergeRequest,
    ) -> Result<()> {
        let strategy = match m.method {
            MergeMethod::Merge => "merge_commit",
            MergeMethod::Squash => "squash",
            MergeMethod::Rebase => {
                return Err(HostingError::Unsupported(
                    "Bitbucket merges here by merge commit or squash.".into(),
                ));
            }
        };
        let message = [m.title.trim(), m.message.trim()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("\n\n");
        let mut body = serde_json::json!({
            "type": "pullrequest",
            "merge_strategy": strategy,
            "close_source_branch": false,
        });
        if !message.is_empty() {
            body["message"] = message.into();
        }
        self.send(
            self.request(
                Method::POST,
                &format!("{}/merge", Self::pr(owner, repo, number)),
            )
            .json(&body),
        )
        .await
        .map(drop)
    }

    /// Decline a pull request. Bitbucket can't reopen a declined one.
    pub async fn set_pull_open(
        &self,
        owner: &str,
        repo: &str,
        number: u64,
        open: bool,
    ) -> Result<PullSummary> {
        if open {
            return Err(HostingError::Unsupported(
                "Bitbucket can't reopen a declined pull request: create a new one.".into(),
            ));
        }
        let r: RawPr = self
            .send_json(
                Method::POST,
                &format!("{}/decline", Self::pr(owner, repo, number)),
                &serde_json::json!({}),
            )
            .await?;
        Ok(r.summary())
    }

    pub async fn delete_branch(&self, owner: &str, repo: &str, branch: &str) -> Result<()> {
        self.send(self.request(
            Method::DELETE,
            &format!("{}/refs/branches/{}", Self::repo(owner, repo), enc(branch)),
        ))
        .await
        .map(drop)
    }

    /// Create a pull request from a branch of this repository (`head` without an owner).
    pub async fn create_pull(&self, owner: &str, repo: &str, new: &NewPull) -> Result<PullSummary> {
        if new.head.contains(':') {
            return Err(HostingError::Unsupported(
                "A pull request from a fork is created on Bitbucket, from the fork's page.".into(),
            ));
        }
        let r: RawPr = self
            .send_json(
                Method::POST,
                &format!("{}/pullrequests", Self::repo(owner, repo)),
                &serde_json::json!({
                    "title": new.title.trim(),
                    "description": new.body,
                    "source": { "branch": { "name": new.head } },
                    "destination": { "branch": { "name": new.base } },
                    "draft": new.draft,
                }),
            )
            .await?;
        Ok(r.summary())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_pull_requests_and_threads() {
        let r: RawPr = serde_json::from_str(
            r#"{"id": 9, "title": "Fix", "state": "DECLINED", "author": {"nickname": "ann", "display_name": "Ann"},
                "created_on": "2024-01-02T00:00:00.000000+00:00", "updated_on": "2024-01-03T00:00:00.000000+00:00",
                "source": {"branch": {"name": "fix"}, "commit": {"hash": "abc123"}, "repository": {"full_name": "ws/repo"}},
                "destination": {"branch": {"name": "main"}}, "links": {"html": {"href": "https://bitbucket.org/ws/repo/pull-requests/9"}},
                "participants": [{"user": {"nickname": "bob"}, "role": "REVIEWER", "approved": false, "state": null}]}"#,
        )
        .unwrap();
        let s = r.summary();
        assert_eq!(
            (s.number, s.state.as_str(), s.author.as_str()),
            (9, "closed", "ann")
        );
        assert_eq!(
            (s.head_repo.as_deref(), s.reviewers.as_slice()),
            (Some("ws/repo"), ["bob".to_owned()].as_slice())
        );
        let parents = HashMap::from([(3, 2), (2, 1)]);
        assert_eq!(root_of(3, &parents), 1);
        assert_eq!(status_state("INPROGRESS"), CheckState::Pending);
    }
}
