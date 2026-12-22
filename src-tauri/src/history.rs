//! History tools: cherry-pick, revert, reset, interactive rebase, blame, file history,
//! commit search, contributors and saving a resolved conflict.

use headspace_git::cli::Outcome;
use headspace_git::{Blame, Contributor, FileRevision, RebasePlan, RebaseStep, ResetMode};
use tauri::State;

use crate::commands::{CmdResult, CommandError, blocking};
use crate::config::AppConfig;
use crate::repo::Repos;
use crate::working::{context, inside, inside_real};

#[tauri::command]
pub async fn repo_cherry_pick(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
    oids: Vec<String>,
    no_commit: bool,
    mainline: bool,
) -> CmdResult<Outcome> {
    let (dir, _, git) = context(&repos, &config, id)?;
    blocking(move || Ok(git.cherry_pick(&dir, &oids, no_commit, mainline)?)).await
}

#[tauri::command]
pub async fn repo_revert(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
    oids: Vec<String>,
    no_commit: bool,
    mainline: bool,
) -> CmdResult<Outcome> {
    let (dir, _, git) = context(&repos, &config, id)?;
    blocking(move || Ok(git.revert(&dir, &oids, no_commit, mainline)?)).await
}

#[tauri::command]
pub async fn repo_reset(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
    rev: String,
    mode: ResetMode,
) -> CmdResult {
    let (dir, _, git) = context(&repos, &config, id)?;
    blocking(move || Ok(git.reset(&dir, &rev, mode)?)).await
}

/// The commits an interactive rebase from `base` (exclusive; `None`: the first commit)
/// would replay.
#[tauri::command]
pub async fn repo_rebase_plan(
    repos: State<'_, Repos>,
    id: u32,
    base: Option<String>,
) -> CmdResult<RebasePlan> {
    let s = repos.get(id)?;
    blocking(move || Ok(s.repo.lock().rebase_plan(base.as_deref())?)).await
}

#[tauri::command]
pub async fn repo_rebase_interactive(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
    onto: Option<String>,
    steps: Vec<RebaseStep>,
    autostash: bool,
) -> CmdResult<Outcome> {
    let (dir, _, git) = context(&repos, &config, id)?;
    let work = repos
        .get(id)?
        .repo
        .lock()
        .git_dir()
        .join("headspace-rebase");
    blocking(move || Ok(git.rebase_interactive(&dir, &work, onto.as_deref(), &steps, autostash)?))
        .await
}

/// Blame a file at a commit, or in the working copy when `rev` is `None`.
#[tauri::command]
pub async fn repo_blame(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
    path: String,
    rev: Option<String>,
) -> CmdResult<Blame> {
    let (dir, _, git) = context(&repos, &config, id)?;
    inside(&dir, &path)?;
    blocking(move || Ok(git.blame(&dir, rev.as_deref(), &path)?)).await
}

#[tauri::command]
pub async fn repo_file_history(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
    path: String,
    rev: Option<String>,
) -> CmdResult<Vec<FileRevision>> {
    let (dir, _, git) = context(&repos, &config, id)?;
    inside(&dir, &path)?;
    blocking(move || Ok(git.file_history(&dir, rev.as_deref(), &path)?)).await
}

/// Rows of the commit list whose subject, author or SHA matches, in list order.
#[tauri::command]
pub async fn repo_search(repos: State<'_, Repos>, id: u32, query: String) -> CmdResult<Vec<usize>> {
    let s = repos.get(id)?;
    blocking(move || Ok(s.history()?.search(&query))).await
}

#[tauri::command]
pub async fn repo_contributors(repos: State<'_, Repos>, id: u32) -> CmdResult<Vec<Contributor>> {
    let s = repos.get(id)?;
    blocking(move || {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        Ok(s.history()?.contributors(now))
    })
    .await
}

/// A working-copy file as text (for the conflict resolver).
#[tauri::command]
pub async fn repo_read_file(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
    path: String,
) -> CmdResult<String> {
    let (dir, _, _) = context(&repos, &config, id)?;
    let full = inside_real(&dir, &path)?;
    blocking(move || {
        let bytes = std::fs::read(&full)
            .map_err(|e| CommandError::Other(format!("Could not read {path}: {e}")))?;
        String::from_utf8(bytes).map_err(|_| {
            CommandError::Other(format!(
                "{path} is not text: resolve it with Take Ours or Take Theirs."
            ))
        })
    })
    .await
}

/// Save a resolved file and mark it resolved (stage it).
#[tauri::command]
pub async fn repo_resolve_file(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
    path: String,
    content: String,
) -> CmdResult {
    let (dir, _, git) = context(&repos, &config, id)?;
    let full = inside_real(&dir, &path)?;
    blocking(move || {
        std::fs::write(&full, content)
            .map_err(|e| CommandError::Other(format!("Could not save {path}: {e}")))?;
        Ok(git.stage(&dir, &[path])?)
    })
    .await
}
