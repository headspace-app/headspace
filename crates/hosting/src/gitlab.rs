//! The GitLab REST API (v4; gitlab.com and self-managed): the signed-in user, merge requests
//! with their changes, commits, approvals, pipelines and discussions, and acting on them.
//! Merge requests are mapped onto the same types as GitHub's pull requests.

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
    HostingError::Api(format!("GitLab: {msg}"))
}

// ---- GitLab's shapes

#[derive(Deserialize)]
struct RawUser {
    username: String,
    #[serde(default)]
    name: Option<String>,
}

#[derive(Deserialize)]
struct RawDiffRefs {
    base_sha: Option<String>,
    start_sha: Option<String>,
    head_sha: Option<String>,
}

#[derive(Deserialize)]
struct RawMr {
    iid: u64,
    title: String,
    state: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    work_in_progress: bool,
    author: Option<RawUser>,
    created_at: String,
    updated_at: String,
    source_branch: String,
    target_branch: String,
    source_project_id: u64,
    target_project_id: u64,
    sha: Option<String>,
    web_url: String,
    #[serde(default)]
    labels: Vec<String>,
    #[serde(default)]
    reviewers: Vec<RawUser>,
    // Only in the single merge request.
    description: Option<String>,
    #[serde(default)]
    has_conflicts: bool,
    detailed_merge_status: Option<String>,
    merge_status: Option<String>,
    changes_count: Option<String>,
    diff_refs: Option<RawDiffRefs>,
}

impl RawMr {
    fn summary(&self, head_repo: Option<String>) -> PullSummary {
        PullSummary {
            number: self.iid,
            title: self.title.clone(),
            state: match self.state.as_str() {
                "opened" => "open",
                "merged" => "merged",
                _ => "closed",
            }
            .into(),
            draft: self.draft || self.work_in_progress,
            author: self
                .author
                .as_ref()
                .map(|u| u.username.clone())
                .unwrap_or_default(),
            created: parse_time(&self.created_at),
            updated: parse_time(&self.updated_at),
            head_ref: self.source_branch.clone(),
            head_repo,
            head_sha: self.sha.clone().unwrap_or_default(),
            base_ref: self.target_branch.clone(),
            url: self.web_url.clone(),
            labels: self.labels.clone(),
            reviewers: self.reviewers.iter().map(|u| u.username.clone()).collect(),
        }
    }

    /// `None` while GitLab is still checking; otherwise whether it has no conflicts.
    fn mergeable(&self) -> Option<bool> {
        if self.has_conflicts {
            return Some(false);
        }
        let status = self
            .detailed_merge_status
            .as_deref()
            .or(self.merge_status.as_deref())
            .unwrap_or("");
        // Only these say it can be merged now; the rest (not approved, pipeline must pass or
        // is running, unresolved threads, draft, needs a rebase, blocked…) say it can't yet.
        match status {
            "mergeable" | "can_be_merged" => Some(true),
            "checking"
            | "unchecked"
            | "preparing"
            | "approvals_syncing"
            | "cannot_be_merged_recheck"
            | "" => None,
            _ => Some(false),
        }
    }
}

#[derive(Deserialize)]
struct RawProject {
    path_with_namespace: String,
    #[serde(default)]
    squash_option: Option<String>,
}

#[derive(Deserialize)]
struct RawDiff {
    old_path: String,
    new_path: String,
    #[serde(default)]
    new_file: bool,
    #[serde(default)]
    renamed_file: bool,
    #[serde(default)]
    deleted_file: bool,
    #[serde(default)]
    diff: String,
}

#[derive(Deserialize)]
struct RawChanges {
    changes: Vec<RawDiff>,
}

#[derive(Deserialize)]
struct RawCommit {
    id: String,
    title: String,
    #[serde(default)]
    author_name: Option<String>,
    authored_date: Option<String>,
    created_at: Option<String>,
}

#[derive(Deserialize)]
struct RawApprovedBy {
    user: RawUser,
}

#[derive(Deserialize)]
struct RawApprovals {
    #[serde(default)]
    approved_by: Vec<RawApprovedBy>,
}

#[derive(Deserialize)]
struct RawReviewer {
    user: RawUser,
    state: Option<String>,
}

#[derive(Deserialize)]
struct RawStatus {
    id: u64,
    name: String,
    status: String,
    #[serde(default)]
    allow_failure: bool,
    target_url: Option<String>,
    description: Option<String>,
}

#[derive(Deserialize)]
struct RawPosition {
    new_path: Option<String>,
    old_path: Option<String>,
    new_line: Option<u64>,
    old_line: Option<u64>,
}

#[derive(Deserialize)]
struct RawNote {
    id: u64,
    #[serde(rename = "type")]
    kind: Option<String>,
    #[serde(default)]
    body: String,
    author: Option<RawUser>,
    created_at: String,
    #[serde(default)]
    system: bool,
    position: Option<RawPosition>,
}

#[derive(Deserialize)]
struct RawDiscussion {
    id: String,
    notes: Vec<RawNote>,
}

#[derive(Deserialize)]
struct RawMessage {
    message: Option<serde_json::Value>,
    error: Option<String>,
}

fn status_state(status: &str, allow_failure: bool) -> CheckState {
    match status {
        "success" => CheckState::Success,
        "failed" if allow_failure => CheckState::Neutral,
        "failed" => CheckState::Failure,
        "canceled" | "canceling" => CheckState::Failure,
        "skipped" => CheckState::Skipped,
        "manual" => CheckState::Neutral,
        _ => CheckState::Pending,
    }
}

/// A line comment from a note on the diff.
fn line_comment(n: RawNote, thread: &str, root: Option<&RawPosition>, web: &str) -> ReviewComment {
    let pos = n.position.as_ref().or(root);
    let (line, side) = match pos.map(|p| (p.new_line, p.old_line)) {
        Some((Some(l), _)) => (Some(l), "RIGHT"),
        Some((None, Some(l))) => (Some(l), "LEFT"),
        _ => (None, "RIGHT"),
    };
    ReviewComment {
        id: n.id,
        author: n.author.map(|u| u.username).unwrap_or_default(),
        body: n.body,
        time: parse_time(&n.created_at),
        url: format!("{web}#note_{}", n.id),
        path: pos
            .and_then(|p| p.new_path.clone().or_else(|| p.old_path.clone()))
            .unwrap_or_default(),
        line,
        original_line: line,
        side: side.into(),
        thread: thread.to_owned(),
    }
}

// ---- Client

pub struct GitLab {
    http: Client,
    api: String,
    token: String,
}

impl GitLab {
    /// A client for `api` (`https://host/api/v4`) with a personal access token.
    pub fn new(api: &str, token: &str) -> Result<Self> {
        let token = token.trim();
        if token.is_empty() {
            return Err(HostingError::Auth("GitLab"));
        }
        Ok(Self {
            http: http()?,
            api: api.trim_end_matches('/').to_owned(),
            token: token.to_owned(),
        })
    }

    fn request(&self, method: Method, path: &str) -> RequestBuilder {
        self.http
            .request(method, format!("{}{path}", self.api))
            // A standard header, which HTTP clients drop on redirects elsewhere (GitLab
            // takes personal access tokens as Bearer tokens).
            .bearer_auth(&self.token)
    }

    async fn send(&self, req: RequestBuilder) -> Result<Response> {
        let resp = req.send().await.map_err(network)?;
        let status = resp.status();
        if status.is_success() {
            return Ok(resp);
        }
        let m = resp.json::<RawMessage>().await.ok();
        let message = m
            .and_then(|m| {
                m.message
                    .map(|v| match v {
                        serde_json::Value::String(s) => s,
                        other => other.to_string(),
                    })
                    .or(m.error)
            })
            .unwrap_or_else(|| status.to_string());
        Err(match status {
            StatusCode::UNAUTHORIZED => HostingError::Auth("GitLab"),
            StatusCode::TOO_MANY_REQUESTS => HostingError::RateLimited("GitLab"),
            StatusCode::NOT_FOUND => HostingError::NotFound(
                "Not found on GitLab, or the signed-in account has no access to it.".into(),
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

    async fn get_all<T: DeserializeOwned>(&self, path: &str) -> Result<Vec<T>> {
        let sep = if path.contains('?') { '&' } else { '?' };
        let mut out = Vec::new();
        for page in 1..=MAX_PAGES {
            let items: Vec<T> = self
                .get(&format!("{path}{sep}per_page=100&page={page}"))
                .await?;
            let done = items.len() < 100;
            out.extend(items);
            if done {
                break;
            }
        }
        Ok(out)
    }

    fn project(owner: &str, repo: &str) -> String {
        format!("/projects/{}", enc(&format!("{owner}/{repo}")))
    }

    fn mr(owner: &str, repo: &str, number: u64) -> String {
        format!("{}/merge_requests/{number}", Self::project(owner, repo))
    }

    /// The web page of a merge request, for comment links.
    fn web(&self, owner: &str, repo: &str, number: u64) -> String {
        let base = self.api.trim_end_matches("/api/v4");
        format!("{base}/{owner}/{repo}/-/merge_requests/{number}")
    }

    pub async fn user(&self) -> Result<User> {
        let u: RawUser = self.get("/user").await?;
        Ok(User {
            login: u.username,
            name: u.name.filter(|n| !n.is_empty()),
        })
    }

    /// `owner/name` of the source project of merge requests from forks.
    async fn head_repos(&self, owner: &str, repo: &str, raw: &[RawMr]) -> HashMap<u64, String> {
        let mut out = HashMap::new();
        for r in raw {
            if r.source_project_id == r.target_project_id {
                out.insert(r.source_project_id, format!("{owner}/{repo}"));
            } else if let std::collections::hash_map::Entry::Vacant(e) =
                out.entry(r.source_project_id)
                && let Ok(p) = self
                    .get::<RawProject>(&format!("/projects/{}", r.source_project_id))
                    .await
            {
                e.insert(p.path_with_namespace);
            }
        }
        out
    }

    async fn summaries(&self, owner: &str, repo: &str, raw: Vec<RawMr>) -> Vec<PullSummary> {
        let heads = self.head_repos(owner, repo, &raw).await;
        raw.iter()
            .map(|r| r.summary(heads.get(&r.source_project_id).cloned()))
            .collect()
    }

    /// One page (50) of merge requests, most recently updated first. Closed ones include
    /// merged ones (as on GitHub): that page holds up to 50 of each.
    pub async fn pulls(
        &self,
        owner: &str,
        repo: &str,
        state: PullState,
        page: u32,
    ) -> Result<Vec<PullSummary>> {
        let base = format!(
            "{}/merge_requests?order_by=updated_at&sort=desc&per_page=50&page={page}",
            Self::project(owner, repo)
        );
        let mut raw: Vec<RawMr> = match state {
            PullState::Open => self.get(&format!("{base}&state=opened")).await?,
            PullState::All => self.get(&format!("{base}&state=all")).await?,
            PullState::Closed => {
                let mut merged: Vec<RawMr> = self.get(&format!("{base}&state=merged")).await?;
                let closed: Vec<RawMr> = self.get(&format!("{base}&state=closed")).await?;
                merged.extend(closed);
                merged
            }
        };
        raw.sort_by_key(|r| std::cmp::Reverse(parse_time(&r.updated_at)));
        Ok(self.summaries(owner, repo, raw).await)
    }

    async fn raw_mr(&self, owner: &str, repo: &str, number: u64) -> Result<RawMr> {
        self.get(&Self::mr(owner, repo, number)).await
    }

    /// Additions, deletions and the commit count aren't in GitLab's answer: they are filled
    /// in from the changes and commits (see the app's pull request view).
    pub async fn pull(&self, owner: &str, repo: &str, number: u64) -> Result<PullDetail> {
        let r = self.raw_mr(owner, repo, number).await?;
        let body = r.description.clone().unwrap_or_default();
        let changed_files = r
            .changes_count
            .as_deref()
            .and_then(|c| c.trim_end_matches('+').parse().ok())
            .unwrap_or(0);
        let mergeable = r.mergeable();
        let summary = self.summaries(owner, repo, vec![r]).await.remove(0);
        Ok(PullDetail {
            summary,
            body,
            additions: 0,
            deletions: 0,
            changed_files,
            commits: 0,
            mergeable,
        })
    }

    pub async fn pull_files(&self, owner: &str, repo: &str, number: u64) -> Result<Vec<PullFile>> {
        let mr = Self::mr(owner, repo, number);
        let raw: Vec<RawDiff> = match self.get_all(&format!("{mr}/diffs")).await {
            Ok(r) => r,
            // Before GitLab 15.7: the changes endpoint.
            Err(HostingError::NotFound(_)) => {
                self.get::<RawChanges>(&format!("{mr}/changes"))
                    .await?
                    .changes
            }
            Err(e) => return Err(e),
        };
        Ok(raw
            .into_iter()
            .map(|d| {
                let (additions, deletions) = patch::count(&d.diff);
                PullFile {
                    status: if d.new_file {
                        "added"
                    } else if d.deleted_file {
                        "removed"
                    } else if d.renamed_file {
                        "renamed"
                    } else {
                        "modified"
                    }
                    .into(),
                    previous_path: (d.renamed_file).then(|| d.old_path.clone()),
                    path: if d.deleted_file {
                        d.old_path
                    } else {
                        d.new_path
                    },
                    additions,
                    deletions,
                    patch: (!d.diff.is_empty()).then_some(d.diff),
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
            .get_all(&format!("{}/commits", Self::mr(owner, repo, number)))
            .await?;
        Ok(raw
            .into_iter()
            .rev()
            .map(|c| PullCommit {
                summary: c.title,
                author: c.author_name.unwrap_or_default(),
                time: c
                    .authored_date
                    .or(c.created_at)
                    .as_deref()
                    .map(parse_time)
                    .unwrap_or(0),
                sha: c.id,
            })
            .collect())
    }

    /// Approvals, and reviewers who asked for changes or reviewed (newer GitLab).
    pub async fn reviews(&self, owner: &str, repo: &str, number: u64) -> Result<Vec<Review>> {
        let mr = Self::mr(owner, repo, number);
        let approvals: RawApprovals = self.get(&format!("{mr}/approvals")).await?;
        let mut out: Vec<Review> = approvals
            .approved_by
            .into_iter()
            .map(|a| Review {
                author: a.user.username,
                state: "APPROVED".into(),
                time: 0,
            })
            .collect();
        let reviewers: Vec<RawReviewer> = self
            .get(&format!("{mr}/reviewers"))
            .await
            .unwrap_or_default();
        for r in reviewers {
            let state = match r.state.as_deref() {
                Some("requested_changes") => "CHANGES_REQUESTED",
                Some("reviewed") => "COMMENTED",
                _ => continue,
            };
            if !out.iter().any(|o| o.author == r.user.username) {
                out.push(Review {
                    author: r.user.username,
                    state: state.into(),
                    time: 0,
                });
            }
        }
        Ok(out)
    }

    /// The commit's pipeline jobs and external statuses (the latest run of each).
    pub async fn checks(&self, owner: &str, repo: &str, sha: &str) -> Result<Vec<Check>> {
        let mut raw: Vec<RawStatus> = self
            .get(&format!(
                "{}/repository/commits/{sha}/statuses?per_page=100",
                Self::project(owner, repo)
            ))
            .await?;
        raw.sort_by_key(|s| std::cmp::Reverse(s.id));
        let mut seen = std::collections::HashSet::new();
        let mut out: Vec<Check> = raw
            .into_iter()
            .filter(|s| seen.insert(s.name.clone()))
            .map(|s| Check {
                state: status_state(&s.status, s.allow_failure),
                detail: s.description.filter(|d| !d.is_empty()).or(Some(s.status)),
                name: s.name,
                url: s.target_url,
            })
            .collect();
        sort_checks(&mut out);
        Ok(out)
    }

    async fn discussions(
        &self,
        owner: &str,
        repo: &str,
        number: u64,
    ) -> Result<Vec<RawDiscussion>> {
        self.get_all(&format!("{}/discussions", Self::mr(owner, repo, number)))
            .await
    }

    /// The conversation: notes not on the diff, oldest first (system notes left out).
    pub async fn comments(&self, owner: &str, repo: &str, number: u64) -> Result<Vec<Comment>> {
        let web = self.web(owner, repo, number);
        let mut out: Vec<Comment> = self
            .discussions(owner, repo, number)
            .await?
            .into_iter()
            .filter(|d| {
                d.notes
                    .first()
                    .is_some_and(|n| n.kind.as_deref() != Some("DiffNote"))
            })
            .flat_map(|d| d.notes)
            .filter(|n| !n.system)
            .map(|n| Comment {
                id: n.id,
                author: n.author.map(|u| u.username).unwrap_or_default(),
                body: n.body,
                time: parse_time(&n.created_at),
                url: format!("{web}#note_{}", n.id),
            })
            .collect();
        out.sort_by_key(|c| c.time);
        Ok(out)
    }

    /// Discussions on lines of the diff.
    pub async fn review_comments(
        &self,
        owner: &str,
        repo: &str,
        number: u64,
    ) -> Result<Vec<ReviewComment>> {
        let web = self.web(owner, repo, number);
        let mut out = Vec::new();
        for d in self.discussions(owner, repo, number).await? {
            let Some(first) = d.notes.first() else {
                continue;
            };
            if first.kind.as_deref() != Some("DiffNote") {
                continue;
            }
            let mut notes = d.notes.into_iter();
            let first = notes.next().expect("checked above");
            let root = first.position.as_ref().map(|p| RawPosition {
                new_path: p.new_path.clone(),
                old_path: p.old_path.clone(),
                new_line: p.new_line,
                old_line: p.old_line,
            });
            out.push(line_comment(first, &d.id, None, &web));
            for n in notes.filter(|n| !n.system) {
                out.push(line_comment(n, &d.id, root.as_ref(), &web));
            }
        }
        Ok(out)
    }

    pub async fn add_comment(
        &self,
        owner: &str,
        repo: &str,
        number: u64,
        body: &str,
    ) -> Result<Comment> {
        let n: RawNote = self
            .send_json(
                Method::POST,
                &format!("{}/notes", Self::mr(owner, repo, number)),
                &serde_json::json!({ "body": body }),
            )
            .await?;
        Ok(Comment {
            url: format!("{}#note_{}", self.web(owner, repo, number), n.id),
            id: n.id,
            author: n.author.map(|u| u.username).unwrap_or_default(),
            body: n.body,
            time: parse_time(&n.created_at),
        })
    }

    /// Start a discussion on a line of the diff (GitLab pins it to the merge request's
    /// current versions; `sha` is not needed).
    pub async fn add_review_comment(
        &self,
        owner: &str,
        repo: &str,
        number: u64,
        _sha: &str,
        new: &NewReviewComment,
    ) -> Result<ReviewComment> {
        let r = self.raw_mr(owner, repo, number).await?;
        let refs = r
            .diff_refs
            .ok_or_else(|| api("the merge request has no diff yet"))?;
        let (new_line, old_line) = if new.side == "LEFT" {
            (new.other_line, Some(new.line))
        } else {
            (Some(new.line), new.other_line)
        };
        let mut position = serde_json::json!({
            "position_type": "text",
            "base_sha": refs.base_sha,
            "start_sha": refs.start_sha,
            "head_sha": refs.head_sha,
            "new_path": new.path,
            "old_path": new.old_path.as_deref().unwrap_or(&new.path),
        });
        if let Some(l) = new_line {
            position["new_line"] = l.into();
        }
        if let Some(l) = old_line {
            position["old_line"] = l.into();
        }
        let d: RawDiscussion = self
            .send_json(
                Method::POST,
                &format!("{}/discussions", Self::mr(owner, repo, number)),
                &serde_json::json!({ "body": new.body, "position": position }),
            )
            .await?;
        let web = self.web(owner, repo, number);
        let note = d
            .notes
            .into_iter()
            .next()
            .ok_or_else(|| api("no comment in the answer"))?;
        Ok(line_comment(note, &d.id, None, &web))
    }

    /// Answer a discussion (`thread` is its id).
    pub async fn reply_review_comment(
        &self,
        owner: &str,
        repo: &str,
        number: u64,
        thread: &str,
        body: &str,
    ) -> Result<ReviewComment> {
        let n: RawNote = self
            .send_json(
                Method::POST,
                &format!(
                    "{}/discussions/{}/notes",
                    Self::mr(owner, repo, number),
                    enc(thread)
                ),
                &serde_json::json!({ "body": body }),
            )
            .await?;
        Ok(line_comment(
            n,
            thread,
            None,
            &self.web(owner, repo, number),
        ))
    }

    /// Approve (with the summary as a comment), or comment. GitLab's REST API has no way to
    /// request changes.
    pub async fn submit_review(
        &self,
        owner: &str,
        repo: &str,
        number: u64,
        event: ReviewEvent,
        body: &str,
    ) -> Result<()> {
        let mr = Self::mr(owner, repo, number);
        match event {
            ReviewEvent::Approve => {
                self.send(self.request(Method::POST, &format!("{mr}/approve")))
                    .await?;
            }
            ReviewEvent::RequestChanges => {
                return Err(HostingError::Unsupported(
                    "GitLab can't request changes through its API: leave a comment instead.".into(),
                ));
            }
            ReviewEvent::Comment => {}
        }
        if !body.trim().is_empty() {
            self.add_comment(owner, repo, number, body).await?;
        }
        Ok(())
    }

    /// Merge, and squash unless the project forbids it (or only squash, if it requires it).
    pub async fn merge_methods(&self, owner: &str, repo: &str) -> Result<Vec<MergeMethod>> {
        let p: RawProject = self.get(&Self::project(owner, repo)).await?;
        Ok(match p.squash_option.as_deref() {
            Some("never") => vec![MergeMethod::Merge],
            Some("always") => vec![MergeMethod::Squash],
            _ => vec![MergeMethod::Merge, MergeMethod::Squash],
        })
    }

    pub async fn merge_pull(
        &self,
        owner: &str,
        repo: &str,
        number: u64,
        m: &MergeRequest,
    ) -> Result<()> {
        if m.method == MergeMethod::Rebase {
            return Err(HostingError::Unsupported(
                "GitLab merges by merge commit or squash here; rebasing follows the project's settings.".into(),
            ));
        }
        let squash = m.method == MergeMethod::Squash;
        let message = [m.title.trim(), m.message.trim()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("\n\n");
        let mut body = serde_json::json!({ "sha": m.sha, "squash": squash });
        if !message.is_empty() {
            let key = if squash {
                "squash_commit_message"
            } else {
                "merge_commit_message"
            };
            body[key] = message.into();
        }
        self.send(
            self.request(
                Method::PUT,
                &format!("{}/merge", Self::mr(owner, repo, number)),
            )
            .json(&body),
        )
        .await
        .map(drop)
    }

    pub async fn set_pull_open(
        &self,
        owner: &str,
        repo: &str,
        number: u64,
        open: bool,
    ) -> Result<PullSummary> {
        let r: RawMr = self
            .send_json(
                Method::PUT,
                &Self::mr(owner, repo, number),
                &serde_json::json!({ "state_event": if open { "reopen" } else { "close" } }),
            )
            .await?;
        Ok(self.summaries(owner, repo, vec![r]).await.remove(0))
    }

    pub async fn delete_branch(&self, owner: &str, repo: &str, branch: &str) -> Result<()> {
        self.send(self.request(
            Method::DELETE,
            &format!(
                "{}/repository/branches/{}",
                Self::project(owner, repo),
                enc(branch)
            ),
        ))
        .await
        .map(drop)
    }

    /// Create a merge request from a branch of this project (`head` without an owner).
    pub async fn create_pull(&self, owner: &str, repo: &str, new: &NewPull) -> Result<PullSummary> {
        if new.head.contains(':') {
            return Err(HostingError::Unsupported(
                "A merge request from a fork is created on GitLab, from the fork's page.".into(),
            ));
        }
        let title = if new.draft {
            format!("Draft: {}", new.title.trim())
        } else {
            new.title.trim().to_owned()
        };
        let r: RawMr = self
            .send_json(
                Method::POST,
                &format!("{}/merge_requests", Self::project(owner, repo)),
                &serde_json::json!({
                    "source_branch": new.head,
                    "target_branch": new.base,
                    "title": title,
                    "description": new.body,
                }),
            )
            .await?;
        Ok(r.summary(Some(format!("{owner}/{repo}"))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_states_and_mergeability() {
        let mut r: RawMr = serde_json::from_str(
            r#"{"iid": 4, "title": "Draft: x", "state": "opened", "draft": true, "author": {"username": "ann"},
                "created_at": "2024-01-02T00:00:00.000Z", "updated_at": "2024-01-03T00:00:00.000Z",
                "source_branch": "feat", "target_branch": "main", "source_project_id": 1,
                "target_project_id": 1, "sha": "abc", "web_url": "https://gitlab.com/g/p/-/merge_requests/4",
                "labels": ["bug"], "reviewers": [{"username": "bob"}], "detailed_merge_status": "mergeable"}"#,
        )
        .unwrap();
        let s = r.summary(Some("g/p".into()));
        assert_eq!((s.number, s.state.as_str(), s.draft), (4, "open", true));
        assert_eq!(s.reviewers, ["bob"]);
        assert_eq!(r.mergeable(), Some(true));
        r.detailed_merge_status = Some("checking".into());
        assert_eq!(r.mergeable(), None);
        r.has_conflicts = true;
        assert_eq!(r.mergeable(), Some(false));
        assert_eq!(status_state("failed", true), CheckState::Neutral);
        assert_eq!(status_state("running", false), CheckState::Pending);
    }
}
