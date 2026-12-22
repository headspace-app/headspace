//! The GitHub REST API (github.com and GitHub Enterprise): the signed-in user, pull
//! requests with their files, commits, reviews and checks, creating a pull request, and the
//! OAuth device flow for signing in from the browser.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use reqwest::{Client, Method, RequestBuilder, Response, StatusCode};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::error::{HostingError, Result};
use crate::service::enc;
use crate::time::parse_time;

/// Most pages read for long lists (files, commits): 100 items each.
const MAX_PAGES: usize = 30;

/// A GitHub error message, with the service's name in front.
fn api(msg: impl std::fmt::Display) -> HostingError {
    HostingError::Api(format!("GitHub: {msg}"))
}

pub(crate) fn http() -> Result<Client> {
    // reqwest is built without a bundled crypto provider: use ring.
    if rustls::crypto::CryptoProvider::get_default().is_none() {
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
    }
    // Redirects are followed only on the same server (scheme, host and port): requests
    // carry a token, which mustn't reach another server or go out over plain http.
    let redirects = reqwest::redirect::Policy::custom(|attempt| {
        let origin = |u: &reqwest::Url| {
            (
                u.scheme().to_owned(),
                u.host_str().map(str::to_owned),
                u.port_or_known_default(),
            )
        };
        let same = attempt
            .previous()
            .first()
            .is_some_and(|first| origin(first) == origin(attempt.url()));
        if same && attempt.previous().len() < 10 {
            attempt.follow()
        } else {
            attempt.stop()
        }
    });
    Client::builder()
        .redirect(redirects)
        .user_agent(concat!("Headspace/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|e| HostingError::Network(e.to_string()))
}

pub(crate) fn network(e: reqwest::Error) -> HostingError {
    let host = e
        .url()
        .and_then(|u| u.host_str().map(str::to_owned))
        .unwrap_or_else(|| "GitHub".into());
    HostingError::Network(host)
}

// ---- What the UI gets

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct User {
    pub login: String,
    pub name: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PullState {
    Open,
    Closed,
    All,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PullSummary {
    pub number: u64,
    pub title: String,
    /// `open`, `closed` or `merged`.
    pub state: String,
    pub draft: bool,
    pub author: String,
    pub created: i64,
    pub updated: i64,
    /// The branch with the changes, and the repository it is in (`owner/name`; `None` when
    /// that repository was deleted).
    pub head_ref: String,
    pub head_repo: Option<String>,
    pub head_sha: String,
    pub base_ref: String,
    pub url: String,
    pub labels: Vec<String>,
    pub reviewers: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PullDetail {
    #[serde(flatten)]
    pub summary: PullSummary,
    pub body: String,
    pub additions: u64,
    pub deletions: u64,
    pub changed_files: u64,
    pub commits: u64,
    /// `None` while GitHub is still working it out.
    pub mergeable: Option<bool>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PullFile {
    pub path: String,
    pub previous_path: Option<String>,
    /// `added`, `removed`, `modified`, `renamed`, `copied`, `changed`, `unchanged`.
    pub status: String,
    pub additions: u64,
    pub deletions: u64,
    /// The unified diff's hunks; `None` for binary or very large files.
    pub patch: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PullCommit {
    pub sha: String,
    pub summary: String,
    pub author: String,
    pub time: i64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Review {
    pub author: String,
    /// `APPROVED`, `CHANGES_REQUESTED`, `COMMENTED`, `DISMISSED`, `PENDING`.
    pub state: String,
    pub time: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CheckState {
    Success,
    Failure,
    Pending,
    Neutral,
    Skipped,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Check {
    pub name: String,
    pub state: CheckState,
    pub detail: Option<String>,
    pub url: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NewPull {
    pub title: String,
    pub body: String,
    /// `branch`, or `owner:branch` for a branch in a fork.
    pub head: String,
    pub base: String,
    pub draft: bool,
}

/// A comment in a pull request's conversation.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Comment {
    pub id: u64,
    pub author: String,
    pub body: String,
    pub time: i64,
    pub url: String,
}

/// A review comment on a line of a pull request's diff.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ReviewComment {
    pub id: u64,
    pub author: String,
    pub body: String,
    pub time: i64,
    pub url: String,
    pub path: String,
    /// The line in the current diff; `None` when the code changed since (outdated).
    pub line: Option<u64>,
    /// The line it was written on, in the diff of its commit.
    pub original_line: Option<u64>,
    /// `RIGHT` (the new file) or `LEFT` (the old file).
    pub side: String,
    /// The thread it belongs to, for grouping and replying (GitHub and Bitbucket: its first
    /// comment's id; GitLab: the discussion's id).
    pub thread: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NewReviewComment {
    pub body: String,
    pub path: String,
    /// The file's path before the pull request, when it was renamed.
    #[serde(default)]
    pub old_path: Option<String>,
    pub line: u64,
    /// `RIGHT` or `LEFT`.
    pub side: String,
    /// An unchanged line's number on the other side (GitLab wants both).
    #[serde(default)]
    pub other_line: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MergeMethod {
    Merge,
    Squash,
    Rebase,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MergeRequest {
    pub method: MergeMethod,
    /// Merge and squash only; empty: GitHub's default.
    pub title: String,
    pub message: String,
    /// The head commit the user saw: GitHub refuses if the branch moved since.
    pub sha: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ReviewEvent {
    Approve,
    RequestChanges,
    Comment,
}

// ---- GitHub's shapes

#[derive(Deserialize)]
struct RawUser {
    login: String,
    #[serde(default)]
    name: Option<String>,
}

#[derive(Deserialize)]
struct RawRepo {
    full_name: String,
}

#[derive(Deserialize)]
struct RawBranch {
    #[serde(rename = "ref")]
    name: String,
    sha: String,
    repo: Option<RawRepo>,
}

#[derive(Deserialize)]
struct RawLabel {
    name: String,
}

#[derive(Deserialize)]
struct RawPull {
    number: u64,
    title: String,
    state: String,
    #[serde(default)]
    draft: bool,
    user: Option<RawUser>,
    created_at: String,
    updated_at: String,
    merged_at: Option<String>,
    head: RawBranch,
    base: RawBranch,
    html_url: String,
    #[serde(default)]
    labels: Vec<RawLabel>,
    #[serde(default)]
    requested_reviewers: Vec<RawUser>,
    // Only in the single pull request.
    body: Option<String>,
    additions: Option<u64>,
    deletions: Option<u64>,
    changed_files: Option<u64>,
    commits: Option<u64>,
    mergeable: Option<bool>,
}

impl RawPull {
    fn summary(&self) -> PullSummary {
        PullSummary {
            number: self.number,
            title: self.title.clone(),
            state: if self.merged_at.is_some() {
                "merged".into()
            } else {
                self.state.clone()
            },
            draft: self.draft,
            author: self
                .user
                .as_ref()
                .map(|u| u.login.clone())
                .unwrap_or_default(),
            created: parse_time(&self.created_at),
            updated: parse_time(&self.updated_at),
            head_ref: self.head.name.clone(),
            head_repo: self.head.repo.as_ref().map(|r| r.full_name.clone()),
            head_sha: self.head.sha.clone(),
            base_ref: self.base.name.clone(),
            url: self.html_url.clone(),
            labels: self.labels.iter().map(|l| l.name.clone()).collect(),
            reviewers: self
                .requested_reviewers
                .iter()
                .map(|u| u.login.clone())
                .collect(),
        }
    }
}

#[derive(Deserialize)]
struct RawFile {
    filename: String,
    previous_filename: Option<String>,
    status: String,
    #[serde(default)]
    additions: u64,
    #[serde(default)]
    deletions: u64,
    patch: Option<String>,
}

#[derive(Deserialize)]
struct RawCommitAuthor {
    name: Option<String>,
    date: Option<String>,
}

#[derive(Deserialize)]
struct RawCommitInner {
    message: String,
    author: Option<RawCommitAuthor>,
}

#[derive(Deserialize)]
struct RawCommit {
    sha: String,
    commit: RawCommitInner,
    author: Option<RawUser>,
}

#[derive(Deserialize)]
struct RawReview {
    user: Option<RawUser>,
    state: String,
    submitted_at: Option<String>,
}

#[derive(Deserialize)]
struct RawCheckRun {
    name: String,
    status: String,
    conclusion: Option<String>,
    html_url: Option<String>,
    output: Option<RawCheckOutput>,
}

#[derive(Deserialize)]
struct RawCheckOutput {
    title: Option<String>,
}

#[derive(Deserialize)]
struct RawCheckRuns {
    check_runs: Vec<RawCheckRun>,
}

#[derive(Deserialize)]
struct RawStatus {
    context: String,
    state: String,
    description: Option<String>,
    target_url: Option<String>,
}

#[derive(Deserialize)]
struct RawCombined {
    statuses: Vec<RawStatus>,
}

#[derive(Deserialize)]
struct RawMessage {
    message: Option<String>,
}

#[derive(Deserialize)]
struct RawComment {
    id: u64,
    user: Option<RawUser>,
    #[serde(default)]
    body: Option<String>,
    created_at: String,
    html_url: String,
}

impl RawComment {
    fn comment(self) -> Comment {
        Comment {
            id: self.id,
            author: self.user.map(|u| u.login).unwrap_or_default(),
            body: self.body.unwrap_or_default(),
            time: parse_time(&self.created_at),
            url: self.html_url,
        }
    }
}

#[derive(Deserialize)]
struct RawReviewComment {
    id: u64,
    user: Option<RawUser>,
    #[serde(default)]
    body: Option<String>,
    created_at: String,
    html_url: String,
    path: String,
    line: Option<u64>,
    original_line: Option<u64>,
    side: Option<String>,
    in_reply_to_id: Option<u64>,
}

impl RawReviewComment {
    fn comment(self) -> ReviewComment {
        ReviewComment {
            id: self.id,
            author: self.user.map(|u| u.login).unwrap_or_default(),
            body: self.body.unwrap_or_default(),
            time: parse_time(&self.created_at),
            url: self.html_url,
            path: self.path,
            line: self.line,
            original_line: self.original_line,
            side: self.side.unwrap_or_else(|| "RIGHT".into()),
            thread: self.in_reply_to_id.unwrap_or(self.id).to_string(),
        }
    }
}

#[derive(Deserialize)]
struct RawRepoSettings {
    #[serde(default = "yes")]
    allow_merge_commit: bool,
    #[serde(default = "yes")]
    allow_squash_merge: bool,
    #[serde(default = "yes")]
    allow_rebase_merge: bool,
}

fn yes() -> bool {
    true
}

fn merge_methods(r: &RawRepoSettings) -> Vec<MergeMethod> {
    [
        (r.allow_merge_commit, MergeMethod::Merge),
        (r.allow_squash_merge, MergeMethod::Squash),
        (r.allow_rebase_merge, MergeMethod::Rebase),
    ]
    .into_iter()
    .filter_map(|(on, m)| on.then_some(m))
    .collect()
}

fn check_state(status: &str, conclusion: Option<&str>) -> CheckState {
    if status != "completed" {
        return CheckState::Pending;
    }
    match conclusion {
        Some("success") => CheckState::Success,
        Some("neutral") => CheckState::Neutral,
        Some("skipped") => CheckState::Skipped,
        Some(
            "failure" | "timed_out" | "cancelled" | "action_required" | "startup_failure" | "stale",
        ) => CheckState::Failure,
        _ => CheckState::Neutral,
    }
}

fn status_state(state: &str) -> CheckState {
    match state {
        "success" => CheckState::Success,
        "pending" => CheckState::Pending,
        _ => CheckState::Failure,
    }
}

// ---- Client

pub struct GitHub {
    http: Client,
    api: String,
    token: String,
}

impl GitHub {
    /// A client for `api` (see [`crate::api_base`]) with a token.
    pub fn new(api: &str, token: &str) -> Result<Self> {
        let token = token.trim();
        if token.is_empty() {
            return Err(HostingError::Auth("GitHub"));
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
            .bearer_auth(&self.token)
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
    }

    async fn send(&self, req: RequestBuilder) -> Result<Response> {
        let resp = req.send().await.map_err(network)?;
        let status = resp.status();
        if status.is_success() {
            return Ok(resp);
        }
        let limited = resp
            .headers()
            .get("x-ratelimit-remaining")
            .is_some_and(|v| v.as_bytes() == b"0");
        let message = resp
            .json::<RawMessage>()
            .await
            .ok()
            .and_then(|m| m.message)
            .unwrap_or_else(|| status.to_string());
        Err(match status {
            StatusCode::UNAUTHORIZED => HostingError::Auth("GitHub"),
            StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS if limited => {
                HostingError::RateLimited("GitHub")
            }
            StatusCode::NOT_FOUND => HostingError::NotFound(
                "Not found on GitHub, or the signed-in account has no access to it.".into(),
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

    /// Every page of a list (up to [`MAX_PAGES`] of 100).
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

    pub async fn user(&self) -> Result<User> {
        let u: RawUser = self.get("/user").await?;
        Ok(User {
            login: u.login,
            name: u.name.filter(|n| !n.is_empty()),
        })
    }

    /// One page (50) of pull requests, most recently updated first.
    pub async fn pulls(
        &self,
        owner: &str,
        repo: &str,
        state: PullState,
        page: u32,
    ) -> Result<Vec<PullSummary>> {
        let state = match state {
            PullState::Open => "open",
            PullState::Closed => "closed",
            PullState::All => "all",
        };
        let raw: Vec<RawPull> = self
            .get(&format!(
                "/repos/{owner}/{repo}/pulls?state={state}&sort=updated&direction=desc&per_page=50&page={page}"
            ))
            .await?;
        Ok(raw.iter().map(RawPull::summary).collect())
    }

    pub async fn pull(&self, owner: &str, repo: &str, number: u64) -> Result<PullDetail> {
        let p: RawPull = self
            .get(&format!("/repos/{owner}/{repo}/pulls/{number}"))
            .await?;
        Ok(PullDetail {
            summary: p.summary(),
            body: p.body.clone().unwrap_or_default(),
            additions: p.additions.unwrap_or(0),
            deletions: p.deletions.unwrap_or(0),
            changed_files: p.changed_files.unwrap_or(0),
            commits: p.commits.unwrap_or(0),
            mergeable: p.mergeable,
        })
    }

    pub async fn pull_files(&self, owner: &str, repo: &str, number: u64) -> Result<Vec<PullFile>> {
        let raw: Vec<RawFile> = self
            .get_all(&format!("/repos/{owner}/{repo}/pulls/{number}/files"))
            .await?;
        Ok(raw
            .into_iter()
            .map(|f| PullFile {
                path: f.filename,
                previous_path: f.previous_filename,
                status: f.status,
                additions: f.additions,
                deletions: f.deletions,
                patch: f.patch,
            })
            .collect())
    }

    pub async fn pull_commits(
        &self,
        owner: &str,
        repo: &str,
        number: u64,
    ) -> Result<Vec<PullCommit>> {
        let raw: Vec<RawCommit> = self
            .get_all(&format!("/repos/{owner}/{repo}/pulls/{number}/commits"))
            .await?;
        Ok(raw
            .into_iter()
            .map(|c| {
                let a = c.commit.author.as_ref();
                PullCommit {
                    summary: c
                        .commit
                        .message
                        .lines()
                        .next()
                        .unwrap_or_default()
                        .to_owned(),
                    author: a
                        .and_then(|a| a.name.clone())
                        .or_else(|| c.author.as_ref().map(|u| u.login.clone()))
                        .unwrap_or_default(),
                    time: a
                        .and_then(|a| a.date.as_deref())
                        .map(parse_time)
                        .unwrap_or(0),
                    sha: c.sha,
                }
            })
            .collect())
    }

    /// Each reviewer's latest review that approved or asked for changes (else their latest).
    pub async fn reviews(&self, owner: &str, repo: &str, number: u64) -> Result<Vec<Review>> {
        let raw: Vec<RawReview> = self
            .get_all(&format!("/repos/{owner}/{repo}/pulls/{number}/reviews"))
            .await?;
        Ok(latest_reviews(raw))
    }

    /// Check runs (Actions and apps) and commit statuses of a commit.
    pub async fn checks(&self, owner: &str, repo: &str, sha: &str) -> Result<Vec<Check>> {
        let runs: RawCheckRuns = self
            .get(&format!(
                "/repos/{owner}/{repo}/commits/{sha}/check-runs?per_page=100"
            ))
            .await?;
        let combined: RawCombined = self
            .get(&format!("/repos/{owner}/{repo}/commits/{sha}/status"))
            .await?;
        let mut out: Vec<Check> = runs
            .check_runs
            .into_iter()
            .map(|r| Check {
                state: check_state(&r.status, r.conclusion.as_deref()),
                detail: r.output.and_then(|o| o.title).or(r.conclusion),
                name: r.name,
                url: r.html_url,
            })
            .collect();
        out.extend(combined.statuses.into_iter().map(|s| Check {
            name: s.context,
            state: status_state(&s.state),
            detail: s.description,
            url: s.target_url,
        }));
        sort_checks(&mut out);
        Ok(out)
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

    /// The merge methods the repository allows (merge commit, squash, rebase).
    pub async fn merge_methods(&self, owner: &str, repo: &str) -> Result<Vec<MergeMethod>> {
        let r: RawRepoSettings = self.get(&format!("/repos/{owner}/{repo}")).await?;
        Ok(merge_methods(&r))
    }

    pub async fn merge_pull(
        &self,
        owner: &str,
        repo: &str,
        number: u64,
        m: &MergeRequest,
    ) -> Result<()> {
        let mut body = serde_json::json!({
            "merge_method": match m.method {
                MergeMethod::Merge => "merge",
                MergeMethod::Squash => "squash",
                MergeMethod::Rebase => "rebase",
            },
            "sha": m.sha,
        });
        if m.method != MergeMethod::Rebase {
            if !m.title.trim().is_empty() {
                body["commit_title"] = m.title.trim().into();
            }
            if !m.message.trim().is_empty() {
                body["commit_message"] = m.message.trim().into();
            }
        }
        self.send(
            self.request(
                Method::PUT,
                &format!("/repos/{owner}/{repo}/pulls/{number}/merge"),
            )
            .json(&body),
        )
        .await
        .map(drop)
    }

    /// Close or reopen a pull request.
    pub async fn set_pull_open(
        &self,
        owner: &str,
        repo: &str,
        number: u64,
        open: bool,
    ) -> Result<PullSummary> {
        let raw: RawPull = self
            .send_json(
                Method::PATCH,
                &format!("/repos/{owner}/{repo}/pulls/{number}"),
                &serde_json::json!({ "state": if open { "open" } else { "closed" } }),
            )
            .await?;
        Ok(raw.summary())
    }

    /// Delete a branch of the repository (after merging its pull request).
    pub async fn delete_branch(&self, owner: &str, repo: &str, branch: &str) -> Result<()> {
        self.send(self.request(
            Method::DELETE,
            // Each part encoded (`#`, `?` and `%` are allowed in branch names), `/` kept.
            &format!(
                "/repos/{owner}/{repo}/git/refs/heads/{}",
                branch.split('/').map(enc).collect::<Vec<_>>().join("/")
            ),
        ))
        .await
        .map(drop)
    }

    /// The conversation: comments on the pull request as a whole, oldest first.
    pub async fn comments(&self, owner: &str, repo: &str, number: u64) -> Result<Vec<Comment>> {
        let raw: Vec<RawComment> = self
            .get_all(&format!("/repos/{owner}/{repo}/issues/{number}/comments"))
            .await?;
        Ok(raw.into_iter().map(RawComment::comment).collect())
    }

    pub async fn add_comment(
        &self,
        owner: &str,
        repo: &str,
        number: u64,
        body: &str,
    ) -> Result<Comment> {
        let raw: RawComment = self
            .send_json(
                Method::POST,
                &format!("/repos/{owner}/{repo}/issues/{number}/comments"),
                &serde_json::json!({ "body": body }),
            )
            .await?;
        Ok(raw.comment())
    }

    /// Comments on lines of the diff, oldest first.
    pub async fn review_comments(
        &self,
        owner: &str,
        repo: &str,
        number: u64,
    ) -> Result<Vec<ReviewComment>> {
        let raw: Vec<RawReviewComment> = self
            .get_all(&format!("/repos/{owner}/{repo}/pulls/{number}/comments"))
            .await?;
        Ok(raw.into_iter().map(RawReviewComment::comment).collect())
    }

    /// Comment on a line of the diff at the head commit `sha`.
    pub async fn add_review_comment(
        &self,
        owner: &str,
        repo: &str,
        number: u64,
        sha: &str,
        new: &NewReviewComment,
    ) -> Result<ReviewComment> {
        let raw: RawReviewComment = self
            .send_json(
                Method::POST,
                &format!("/repos/{owner}/{repo}/pulls/{number}/comments"),
                &serde_json::json!({
                    "body": new.body,
                    "commit_id": sha,
                    "path": new.path,
                    "line": new.line,
                    "side": new.side,
                }),
            )
            .await?;
        Ok(raw.comment())
    }

    /// Answer a review comment thread (its first comment's id).
    pub async fn reply_review_comment(
        &self,
        owner: &str,
        repo: &str,
        number: u64,
        thread: &str,
        body: &str,
    ) -> Result<ReviewComment> {
        let to: u64 = thread
            .parse()
            .map_err(|_| api(format!("not a comment thread: {thread}")))?;
        let raw: RawReviewComment = self
            .send_json(
                Method::POST,
                &format!("/repos/{owner}/{repo}/pulls/{number}/comments/{to}/replies"),
                &serde_json::json!({ "body": body }),
            )
            .await?;
        Ok(raw.comment())
    }

    /// Approve, request changes or comment, with an optional summary.
    pub async fn submit_review(
        &self,
        owner: &str,
        repo: &str,
        number: u64,
        event: ReviewEvent,
        body: &str,
    ) -> Result<()> {
        let event = match event {
            ReviewEvent::Approve => "APPROVE",
            ReviewEvent::RequestChanges => "REQUEST_CHANGES",
            ReviewEvent::Comment => "COMMENT",
        };
        self.send(
            self.request(
                Method::POST,
                &format!("/repos/{owner}/{repo}/pulls/{number}/reviews"),
            )
            .json(&serde_json::json!({ "event": event, "body": body })),
        )
        .await
        .map(drop)
    }

    pub async fn create_pull(&self, owner: &str, repo: &str, new: &NewPull) -> Result<PullSummary> {
        let body = serde_json::json!({
            "title": new.title.trim(),
            "body": new.body,
            "head": new.head,
            "base": new.base,
            "draft": new.draft,
        });
        let raw: RawPull = self
            .send(
                self.request(Method::POST, &format!("/repos/{owner}/{repo}/pulls"))
                    .json(&body),
            )
            .await?
            .json()
            .await
            .map_err(|e| api(format!("unexpected answer: {e}")))?;
        Ok(raw.summary())
    }
}

/// Failures first, then pending, then the rest; by name within each.
pub(crate) fn sort_checks(checks: &mut [Check]) {
    checks.sort_by_key(|c| {
        let rank = match c.state {
            CheckState::Failure => 0,
            CheckState::Pending => 1,
            _ => 2,
        };
        (rank, c.name.to_lowercase())
    });
}

fn latest_reviews(raw: Vec<RawReview>) -> Vec<Review> {
    let mut out: Vec<Review> = Vec::new();
    for r in raw {
        let Some(user) = r.user else { continue };
        if r.state == "PENDING" {
            continue;
        }
        let review = Review {
            author: user.login,
            state: r.state,
            time: r.submitted_at.as_deref().map(parse_time).unwrap_or(0),
        };
        let decisive = |s: &str| matches!(s, "APPROVED" | "CHANGES_REQUESTED" | "DISMISSED");
        match out.iter_mut().find(|o| o.author == review.author) {
            // Reviews come oldest first: a later decision replaces an earlier one; a later
            // comment doesn't hide a decision.
            Some(o) if decisive(&review.state) || !decisive(&o.state) => *o = review,
            Some(_) => {}
            None => out.push(review),
        }
    }
    out
}

// ---- Device flow (browser sign-in on github.com)

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DeviceCode {
    #[serde(alias = "device_code")]
    pub device_code: String,
    #[serde(alias = "user_code")]
    pub user_code: String,
    #[serde(alias = "verification_uri")]
    pub verification_uri: String,
    #[serde(alias = "expires_in")]
    pub expires_in: u64,
    pub interval: u64,
}

#[derive(Deserialize)]
struct RawToken {
    access_token: Option<String>,
    error: Option<String>,
    interval: Option<u64>,
}

/// Ask for a code to show the user. `web` is `https://github.com` (or a test server).
pub async fn device_start(web: &str, client_id: &str) -> Result<DeviceCode> {
    if client_id.is_empty() {
        return Err(api(
            "browser sign-in is not set up in this build; use a token",
        ));
    }
    let resp = http()?
        .post(format!("{}/login/device/code", web.trim_end_matches('/')))
        .header("Accept", "application/json")
        .form(&[("client_id", client_id), ("scope", "repo read:org")])
        .send()
        .await
        .map_err(network)?;
    if !resp.status().is_success() {
        return Err(api(format!("sign-in could not start ({})", resp.status())));
    }
    resp.json()
        .await
        .map_err(|e| api(format!("unexpected answer: {e}")))
}

/// Wait until the user approves the code on GitHub, polling as often as GitHub allows.
/// Returns the token.
pub async fn device_wait(
    web: &str,
    client_id: &str,
    code: &DeviceCode,
    cancelled: &AtomicBool,
) -> Result<String> {
    let http = http()?;
    let url = format!("{}/login/oauth/access_token", web.trim_end_matches('/'));
    let mut interval = code.interval.max(1);
    let deadline = std::time::Instant::now() + Duration::from_secs(code.expires_in.max(1));
    loop {
        // Sleep in small steps so Cancel is quick.
        for _ in 0..interval * 4 {
            if cancelled.load(Ordering::Relaxed) {
                return Err(HostingError::Cancelled);
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
        if std::time::Instant::now() > deadline {
            return Err(HostingError::Expired);
        }
        let t: RawToken = http
            .post(&url)
            .header("Accept", "application/json")
            .form(&[
                ("client_id", client_id),
                ("device_code", code.device_code.as_str()),
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
            ])
            .send()
            .await
            .map_err(network)?
            .json()
            .await
            .map_err(|e| api(format!("unexpected answer: {e}")))?;
        if let Some(token) = t.access_token {
            return Ok(token);
        }
        match t.error.as_deref() {
            Some("authorization_pending") => {}
            Some("slow_down") => interval = t.interval.unwrap_or(interval + 5),
            Some("expired_token") => return Err(HostingError::Expired),
            Some("access_denied") => return Err(HostingError::Denied),
            Some(other) => return Err(api(other.replace('_', " "))),
            None => return Err(api("no token in the answer")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn review(user: &str, state: &str, t: &str) -> RawReview {
        RawReview {
            user: Some(RawUser {
                login: user.into(),
                name: None,
            }),
            state: state.into(),
            submitted_at: Some(t.into()),
        }
    }

    #[test]
    fn keeps_each_reviewers_decision() {
        let r = latest_reviews(vec![
            review("ann", "COMMENTED", "2024-01-01T00:00:00Z"),
            review("ann", "APPROVED", "2024-01-02T00:00:00Z"),
            review("ann", "COMMENTED", "2024-01-03T00:00:00Z"),
            review("bob", "CHANGES_REQUESTED", "2024-01-02T00:00:00Z"),
            review("bob", "APPROVED", "2024-01-04T00:00:00Z"),
            review("cy", "PENDING", "2024-01-04T00:00:00Z"),
        ]);
        let states: Vec<(&str, &str)> = r
            .iter()
            .map(|r| (r.author.as_str(), r.state.as_str()))
            .collect();
        assert_eq!(states, [("ann", "APPROVED"), ("bob", "APPROVED")]);
    }

    #[test]
    fn reads_comments_and_merge_settings() {
        let c: RawReviewComment = serde_json::from_str(
            r#"{"id": 7, "user": {"login": "ann"}, "body": "Nit", "created_at": "2024-01-02T00:00:00Z",
                "html_url": "https://github.com/o/r/pull/1#discussion_r7", "path": "src/a.rs",
                "line": null, "original_line": 12, "side": "RIGHT", "in_reply_to_id": 5,
                "position": null, "diff_hunk": "@@ -1 +1 @@"}"#,
        )
        .unwrap();
        let c = c.comment();
        assert_eq!(
            (c.id, c.author.as_str(), c.line, c.original_line),
            (7, "ann", None, Some(12))
        );
        assert_eq!((c.side.as_str(), c.thread.as_str()), ("RIGHT", "5"));

        let i: RawComment = serde_json::from_str(
            r#"{"id": 3, "user": null, "body": null, "created_at": "2024-01-02T00:00:00Z",
                "html_url": "https://github.com/o/r/pull/1#issuecomment-3"}"#,
        )
        .unwrap();
        assert_eq!(i.comment().body, "");

        let r: RawRepoSettings =
            serde_json::from_str(r#"{"allow_merge_commit": false, "allow_rebase_merge": true}"#)
                .unwrap();
        assert_eq!(
            merge_methods(&r),
            [MergeMethod::Squash, MergeMethod::Rebase]
        );
    }

    #[test]
    fn maps_check_states() {
        assert_eq!(check_state("in_progress", None), CheckState::Pending);
        assert_eq!(
            check_state("completed", Some("success")),
            CheckState::Success
        );
        assert_eq!(
            check_state("completed", Some("timed_out")),
            CheckState::Failure
        );
        assert_eq!(
            check_state("completed", Some("skipped")),
            CheckState::Skipped
        );
        assert_eq!(status_state("error"), CheckState::Failure);
        assert_eq!(status_state("pending"), CheckState::Pending);
    }
}
