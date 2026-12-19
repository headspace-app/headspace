//! Pull requests of a repository's GitHub remote: the list, one pull request with its files,
//! commits, reviews and checks, creating one, and the defaults for creating one.

use headspace_hosting::{
    Check, NewPull, PullCommit, PullDetail, PullFile, PullState, PullSummary, Review,
};
use serde::Serialize;
use tauri::State;

use crate::accounts::{Hosting, hosting_error, remote_client};
use crate::commands::CmdResult;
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
    let detail = gh.pull(&r.owner, &r.name, number).await.map_err(fail)?;
    let (files, commits, reviews, checks) = tokio::join!(
        gh.pull_files(&r.owner, &r.name, number),
        gh.pull_commits(&r.owner, &r.name, number),
        gh.reviews(&r.owner, &r.name, number),
        gh.checks(&r.owner, &r.name, &detail.summary.head_sha),
    );
    let (checks, checks_error) = match checks {
        Ok(c) => (c, None),
        Err(e) => (Vec::new(), Some(e.to_string())),
    };
    Ok(PullView {
        detail,
        files: files.map_err(fail)?,
        commits: commits.map_err(fail)?,
        reviews: reviews.map_err(fail)?,
        checks,
        checks_error,
    })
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
pub fn repo_pull_request_defaults(
    repos: State<'_, Repos>,
    id: u32,
    remote: String,
) -> CmdResult<PullDefaults> {
    let s = repos.get(id)?;
    let repo = s.repo.lock();
    Ok(PullDefaults {
        base: repo.remote_default_branch(&remote),
        branches: repo.local_branch_names()?,
    })
}
