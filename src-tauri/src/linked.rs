//! Submodules, worktrees, Git LFS and git flow commands.

use std::sync::Arc;

use headspace_git::{FlowConfig, FlowKind, FlowOutcome, LfsInfo, LfsLock, WorktreeCheckout};
use tauri::State;
use tauri::ipc::Channel;

use crate::askpass::Askpass;
use crate::commands::{CmdResult, CommandError, blocking};
use crate::config::AppConfig;
use crate::ops::{local, network};
use crate::repo::Repos;
use crate::working::context;

// ---- Submodules

/// Clone and check out submodules (all, or the one at `path`) at their recorded commits, as
/// deep as Preferences says.
#[tauri::command]
pub async fn repo_submodule_update(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    askpass: State<'_, Arc<Askpass>>,
    id: u32,
    path: Option<String>,
    progress: Channel<String>,
) -> CmdResult {
    let recursive = config.settings().git.submodules.recursive;
    network(&repos, &config, &askpass, id, progress, move |g, d, p| {
        g.submodule_update(d, path.as_deref(), recursive, p)
    })
    .await
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn repo_submodule_add(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    askpass: State<'_, Arc<Askpass>>,
    id: u32,
    url: String,
    path: String,
    progress: Channel<String>,
) -> CmdResult {
    network(&repos, &config, &askpass, id, progress, move |g, d, p| {
        g.submodule_add(d, &url, &path, p)
    })
    .await
}

#[tauri::command]
pub async fn repo_submodule_sync(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
) -> CmdResult {
    local(&repos, &config, id, |g, d| g.submodule_sync(d)).await
}

#[tauri::command]
pub async fn repo_submodule_remove(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
    path: String,
) -> CmdResult {
    local(&repos, &config, id, move |g, d| {
        g.submodule_remove(d, &path)
    })
    .await
}

// ---- Worktrees

/// A suggested folder for a worktree of `branch`: next to the repository.
#[tauri::command]
pub async fn repo_worktree_folder(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
    branch: String,
) -> CmdResult<String> {
    let (dir, _, _) = context(&repos, &config, id)?;
    let path = headspace_git::worktree_folder(&dir, &branch)?;
    Ok(path.to_string_lossy().into_owned())
}

#[tauri::command]
pub async fn repo_worktree_add(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
    path: String,
    checkout: WorktreeCheckout,
) -> CmdResult {
    if std::path::Path::new(&path)
        .read_dir()
        .is_ok_and(|mut d| d.next().is_some())
    {
        return Err(CommandError::Other(format!(
            "{path} already exists and isn't empty."
        )));
    }
    local(&repos, &config, id, move |g, d| {
        g.worktree_add(d, &path, &checkout)
    })
    .await
}

#[tauri::command]
pub async fn repo_worktree_remove(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
    path: String,
    force: bool,
) -> CmdResult {
    local(&repos, &config, id, move |g, d| {
        g.worktree_remove(d, &path, force)
    })
    .await
}

#[tauri::command]
pub async fn repo_worktree_prune(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
) -> CmdResult {
    local(&repos, &config, id, |g, d| g.worktree_prune(d)).await
}

#[tauri::command]
pub async fn repo_worktree_lock(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
    path: String,
    lock: bool,
) -> CmdResult {
    local(&repos, &config, id, move |g, d| {
        g.worktree_lock(d, &path, lock)
    })
    .await
}

// ---- Git LFS

#[tauri::command]
pub async fn repo_lfs_info(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
) -> CmdResult<LfsInfo> {
    let (dir, _, git) = context(&repos, &config, id)?;
    blocking(move || Ok(git.lfs_info(&dir))).await
}

#[tauri::command]
pub async fn repo_lfs_install(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
) -> CmdResult {
    local(&repos, &config, id, |g, d| g.lfs_install(d)).await
}

#[tauri::command]
pub async fn repo_lfs_pull(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    askpass: State<'_, Arc<Askpass>>,
    id: u32,
    progress: Channel<String>,
) -> CmdResult {
    network(&repos, &config, &askpass, id, progress, |g, d, p| {
        g.lfs_pull(d, p)
    })
    .await
}

/// The file locks on the LFS server (it may ask for credentials).
#[tauri::command]
pub async fn repo_lfs_locks(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    askpass: State<'_, Arc<Askpass>>,
    id: u32,
    progress: Channel<String>,
) -> CmdResult<Vec<LfsLock>> {
    network(&repos, &config, &askpass, id, progress, |g, d, _| {
        g.lfs_locks(d)
    })
    .await
}

/// Lock (`lock: true`) or unlock a file on the LFS server; `force` breaks another's lock.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn repo_lfs_lock(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    askpass: State<'_, Arc<Askpass>>,
    id: u32,
    path: String,
    lock: bool,
    force: bool,
    progress: Channel<String>,
) -> CmdResult {
    network(&repos, &config, &askpass, id, progress, move |g, d, _| {
        if lock {
            g.lfs_lock(d, &path)
        } else {
            g.lfs_unlock(d, &path, force)
        }
    })
    .await
}

/// Track (or with `track: false`, untrack) a pattern; .gitattributes is staged.
#[tauri::command]
pub async fn repo_lfs_track(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
    pattern: String,
    track: bool,
) -> CmdResult {
    local(&repos, &config, id, move |g, d| {
        if track {
            g.lfs_track(d, &pattern)
        } else {
            g.lfs_untrack(d, &pattern)
        }
    })
    .await
}

// ---- Git flow

/// The repository's git flow settings; `None` until set up.
#[tauri::command]
pub async fn repo_flow_config(repos: State<'_, Repos>, id: u32) -> CmdResult<Option<FlowConfig>> {
    let s = repos.get(id)?;
    blocking(move || Ok(s.repo.lock().flow_config()?)).await
}

#[tauri::command]
pub async fn repo_flow_init(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
    flow: FlowConfig,
) -> CmdResult {
    local(&repos, &config, id, move |g, d| g.flow_init(d, &flow)).await
}

async fn flow_of(repos: &Repos, id: u32) -> CmdResult<FlowConfig> {
    let s = repos.get(id)?;
    blocking(move || {
        s.repo
            .lock()
            .flow_config()?
            .ok_or_else(|| CommandError::Other("Git flow isn't set up in this repository.".into()))
    })
    .await
}

/// Start a feature, release or hotfix branch and check it out; returns the branch name.
#[tauri::command]
pub async fn repo_flow_start(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
    kind: FlowKind,
    name: String,
    base: Option<String>,
) -> CmdResult<String> {
    let flow = flow_of(&repos, id).await?;
    local(&repos, &config, id, move |g, d| {
        g.flow_start(d, &flow, kind, &name, base.as_deref())
    })
    .await
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn repo_flow_finish(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
    kind: FlowKind,
    name: String,
    tag_message: Option<String>,
    keep: bool,
) -> CmdResult<FlowOutcome> {
    let flow = flow_of(&repos, id).await?;
    local(&repos, &config, id, move |g, d| {
        g.flow_finish(d, &flow, kind, &name, tag_message.as_deref(), keep)
    })
    .await
}
