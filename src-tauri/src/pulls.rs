//! Pull requests (GitLab: merge requests) of a repository's hosted remote: the list, one pull request with its files,
//! commits, reviews and checks, creating one, and the defaults for creating one.

use headspace_hosting::{
    Check, Comment, MergeMethod, MergeRequest, NewPull, NewReviewComment, PullCommit, PullDetail,
    PullFile, PullState, PullSummary, Review, ReviewComment, ReviewEvent,
};
use serde::Serialize;
use tauri::State;

use crate::accounts::{Hosting, hosted_remotes, hosting_error, remote_client};
use crate::commands::{CmdResult, blocking};
use crate::repo::Repos;

#[tauri::command]
pub async fn repo_pull_requests(
    repos: State<'_, Repos>,
    hosting: State<'_, Hosting>,
    id: u32,
    remote: String,
    state: PullState,
    page: u32,
) -> CmdResult<Vec<PullSummary>> {
    let (gh, account, r) = remote_client(&repos, &hosting, id, &remote).await?;
    gh.pulls(&r.owner, &r.name, state, page.max(1))
        .await
        .map_err(|e| hosting_error(&hosting, &account, e))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PullView {
    pub detail: PullDetail,
    pub files: Vec<PullFile>,
    pub commits: Vec<PullCommit>,
    pub reviews: Vec<Review>,
    pub checks: Vec<Check>,
    /// Checks couldn't be read (the token may not allow it); the rest is still shown.
    pub checks_error: Option<String>,
    /// The conversation, oldest first.
    pub comments: Vec<Comment>,
    /// Comments on lines of the diff, oldest first.
    pub review_comments: Vec<ReviewComment>,
    /// How it can be merged; empty if the repository's settings couldn't be read.
    pub merge_methods: Vec<MergeMethod>,
    /// Parts that couldn't be read (the rest is shown).
    pub problems: Vec<String>,
}

#[tauri::command]
pub async fn repo_pull_request(
    repos: State<'_, Repos>,
    hosting: State<'_, Hosting>,
    id: u32,
    remote: String,
    number: u64,
) -> CmdResult<PullView> {
    let (gh, account, r) = remote_client(&repos, &hosting, id, &remote).await?;
    let fail = |e| hosting_error(&hosting, &account, e);
    let mut detail = gh.pull(&r.owner, &r.name, number).await.map_err(fail)?;
    let (files, commits, reviews, checks, comments, review_comments, methods) = tokio::join!(
        gh.pull_files(&r.owner, &r.name, number),
        gh.pull_commits(&r.owner, &r.name, number),
        gh.reviews(&r.owner, &r.name, number),
        gh.checks(&r.owner, &r.name, &detail.summary.head_sha),
        gh.comments(&r.owner, &r.name, number),
        gh.review_comments(&r.owner, &r.name, number),
        gh.merge_methods(&r.owner, &r.name),
    );
    let files = files.map_err(fail)?;
    let commits = commits.map_err(fail)?;
    // GitLab and Bitbucket don't count these in the pull request itself.
    if detail.additions == 0 && detail.deletions == 0 {
        detail.additions = files.iter().map(|f| f.additions).sum();
        detail.deletions = files.iter().map(|f| f.deletions).sum();
    }
    if detail.changed_files == 0 {
        detail.changed_files = files.len() as u64;
    }
    if detail.commits == 0 {
        detail.commits = commits.len() as u64;
    }
    let (checks, checks_error) = match checks {
        Ok(c) => (c, None),
        Err(e) => (Vec::new(), Some(e.to_string())),
    };
    // Older servers or tokens without every permission can't read some of these: show the
    // pull request without them, saying so.
    let mut problems = Vec::new();
    fn part<T>(
        problems: &mut Vec<String>,
        what: &str,
        r: headspace_hosting::Result<Vec<T>>,
    ) -> Vec<T> {
        r.unwrap_or_else(|e| {
            problems.push(format!("{what} could not be read: {e}"));
            Vec::new()
        })
    }
    let reviews = part(&mut problems, "Reviews", reviews);
    let comments = part(&mut problems, "The conversation", comments);
    let review_comments = part(&mut problems, "Comments on lines", review_comments);
    Ok(PullView {
        detail,
        files,
        commits,
        reviews,
        checks,
        checks_error,
        comments,
        review_comments,
        merge_methods: methods.unwrap_or_default(),
        problems,
    })
}

/// Merge a pull request; `delete_branch` (its head branch, in the same repository) is
/// deleted afterwards.
#[tauri::command]
pub async fn repo_merge_pull_request(
    repos: State<'_, Repos>,
    hosting: State<'_, Hosting>,
    id: u32,
    remote: String,
    number: u64,
    merge: MergeRequest,
    delete_branch: Option<String>,
) -> CmdResult<Option<String>> {
    let (gh, account, r) = remote_client(&repos, &hosting, id, &remote).await?;
    let fail = |e| hosting_error(&hosting, &account, e);
    gh.merge_pull(&r.owner, &r.name, number, &merge)
        .await
        .map_err(fail)?;
    // Merged: a branch that can't be deleted (the server already did, or it's protected)
    // is a note, not a failure.
    if let Some(b) = delete_branch
        && let Err(e) = gh.delete_branch(&r.owner, &r.name, &b).await
    {
        return Ok(Some(format!(
            "The branch “{b}” wasn't deleted: {}",
            fail(e)
        )));
    }
    Ok(None)
}

/// Close (`open: false`) or reopen a pull request.
#[tauri::command]
pub async fn repo_set_pull_request_open(
    repos: State<'_, Repos>,
    hosting: State<'_, Hosting>,
    id: u32,
    remote: String,
    number: u64,
    open: bool,
) -> CmdResult<PullSummary> {
    let (gh, account, r) = remote_client(&repos, &hosting, id, &remote).await?;
    gh.set_pull_open(&r.owner, &r.name, number, open)
        .await
        .map_err(|e| hosting_error(&hosting, &account, e))
}

#[tauri::command]
pub async fn repo_pull_request_comment(
    repos: State<'_, Repos>,
    hosting: State<'_, Hosting>,
    id: u32,
    remote: String,
    number: u64,
    body: String,
) -> CmdResult<Comment> {
    let (gh, account, r) = remote_client(&repos, &hosting, id, &remote).await?;
    gh.add_comment(&r.owner, &r.name, number, &body)
        .await
        .map_err(|e| hosting_error(&hosting, &account, e))
}

/// Comment on a line of the diff (at head commit `sha`), or answer a thread (`thread`).
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn repo_pull_request_line_comment(
    repos: State<'_, Repos>,
    hosting: State<'_, Hosting>,
    id: u32,
    remote: String,
    number: u64,
    sha: String,
    comment: NewReviewComment,
    thread: Option<String>,
) -> CmdResult<ReviewComment> {
    let (gh, account, r) = remote_client(&repos, &hosting, id, &remote).await?;
    let result = match thread {
        Some(t) => {
            gh.reply_review_comment(&r.owner, &r.name, number, &t, &comment.body)
                .await
        }
        None => {
            gh.add_review_comment(&r.owner, &r.name, number, &sha, &comment)
                .await
        }
    };
    result.map_err(|e| hosting_error(&hosting, &account, e))
}

#[tauri::command]
pub async fn repo_pull_request_review(
    repos: State<'_, Repos>,
    hosting: State<'_, Hosting>,
    id: u32,
    remote: String,
    number: u64,
    event: ReviewEvent,
    body: String,
) -> CmdResult<()> {
    let (gh, account, r) = remote_client(&repos, &hosting, id, &remote).await?;
    gh.submit_review(&r.owner, &r.name, number, event, &body)
        .await
        .map_err(|e| hosting_error(&hosting, &account, e))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BranchPull {
    /// The git remote it was found on.
    pub remote: String,
    pub pull: PullSummary,
}

/// Open pull requests of every hosted remote with a signed-in account (the 50 most recently
/// updated of each), for showing next to their branches. Remotes that fail are skipped.
#[tauri::command]
pub async fn repo_branch_pull_requests(
    repos: State<'_, Repos>,
    hosting: State<'_, Hosting>,
    id: u32,
) -> CmdResult<Vec<BranchPull>> {
    let remotes = hosted_remotes(&repos, &hosting, id).await?;
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for r in remotes
        .into_iter()
        .filter(|r| r.service.is_some() && r.account.is_some())
    {
        // Two remotes for the same repository: ask once.
        if !seen.insert(r.repo.web_url().to_lowercase()) {
            continue;
        }
        let Ok((gh, account)) = hosting.client(&r.repo.host).await else {
            continue;
        };
        match gh
            .pulls(&r.repo.owner, &r.repo.name, PullState::Open, 1)
            .await
        {
            Ok(pulls) => out.extend(pulls.into_iter().map(|pull| BranchPull {
                remote: r.remote.clone(),
                pull,
            })),
            Err(e) => {
                let _ = hosting_error(&hosting, &account, e);
            }
        }
    }
    Ok(out)
}

#[tauri::command]
pub async fn repo_create_pull_request(
    repos: State<'_, Repos>,
    hosting: State<'_, Hosting>,
    id: u32,
    remote: String,
    pull: NewPull,
) -> CmdResult<PullSummary> {
    let (gh, account, r) = remote_client(&repos, &hosting, id, &remote).await?;
    gh.create_pull(&r.owner, &r.name, &pull)
        .await
        .map_err(|e| hosting_error(&hosting, &account, e))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PullDefaults {
    /// The remote's default branch, as last fetched.
    pub base: Option<String>,
    pub branches: Vec<String>,
}

#[tauri::command]
pub async fn repo_pull_request_defaults(
    repos: State<'_, Repos>,
    id: u32,
    remote: String,
) -> CmdResult<PullDefaults> {
    let s = repos.get(id)?;
    blocking(move || {
        let repo = s.repo.lock();
        Ok(PullDefaults {
            base: repo.remote_default_branch(&remote),
            branches: repo.local_branch_names()?,
        })
    })
    .await
}
