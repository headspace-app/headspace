//! Working-copy commands: status, staged and unstaged diffs, staging, discarding,
//! committing and stashes. Changes run the user's `git`; reads use libgit2.

use std::path::{Component, Path, PathBuf};

use headspace_git::cli::Git;
use headspace_git::{
    CaseProblems, DiffOptions, FileDiff, FileStatus, LineAction, LineRef, Side, WorkingStatus,
};
use tauri::State;
use tauri::ipc::Response;

use crate::commands::{CmdResult, CommandError, blocking};
use crate::config::AppConfig;
use crate::repo::Repos;

/// The repository's working directory and the `git` to run. Doesn't wait for the
/// repository (another command may hold it for a while, loading history).
pub(crate) fn context(repos: &Repos, config: &AppConfig, id: u32) -> CmdResult<(PathBuf, Git)> {
    let s = repos.get(id)?;
    if s.bare {
        return Err(CommandError::Other(
            "This repository has no working copy.".into(),
        ));
    }
    Ok((s.path.clone(), config.git()))
}

#[tauri::command]
pub async fn repo_status(repos: State<'_, Repos>, id: u32) -> CmdResult<WorkingStatus> {
    let s = repos.get(id)?;
    blocking(move || Ok(s.repo.lock().status()?)).await
}

/// Files a case-insensitive disk can't hold apart, and renames only in case git hasn't seen.
#[tauri::command]
pub async fn repo_case_problems(repos: State<'_, Repos>, id: u32) -> CmdResult<CaseProblems> {
    let s = repos.get(id)?;
    blocking(move || Ok(s.repo.lock().case_problems()?)).await
}

/// Record a rename made on disk only in case (`path` in the repository → `disk`).
#[tauri::command]
pub async fn repo_case_rename(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
    path: String,
    disk: String,
) -> CmdResult {
    crate::ops::local(&repos, &config, id, move |g, d| {
        g.case_rename(d, &path, &disk)
    })
    .await
}

#[tauri::command]
pub async fn repo_working_diff(
    repos: State<'_, Repos>,
    id: u32,
    path: String,
    staged: bool,
    options: Option<DiffOptions>,
) -> CmdResult<FileDiff> {
    let s = repos.get(id)?;
    blocking(move || {
        Ok(s.repo
            .lock()
            .working_diff(&path, staged, options.unwrap_or_default())?)
    })
    .await
}

#[tauri::command]
pub async fn repo_working_bytes(
    repos: State<'_, Repos>,
    id: u32,
    path: String,
    staged: bool,
    side: Side,
) -> CmdResult<Response> {
    let s = repos.get(id)?;
    blocking(move || {
        Ok(Response::new(
            s.repo.lock().working_bytes(&path, staged, side)?,
        ))
    })
    .await
}

#[tauri::command]
pub async fn repo_stage(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
    paths: Vec<String>,
) -> CmdResult {
    let (dir, git) = context(&repos, &config, id)?;
    blocking(move || Ok(git.stage(&dir, &paths)?)).await
}

#[tauri::command]
pub async fn repo_unstage(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
    paths: Vec<String>,
) -> CmdResult {
    let (dir, git) = context(&repos, &config, id)?;
    let s = repos.get(id)?;
    blocking(move || {
        let has_head = !s.repo.lock().info()?.head.unborn;
        Ok(git.unstage(&dir, &paths, has_head)?)
    })
    .await
}

/// Throw away unstaged changes to whole files; untracked files are deleted.
#[tauri::command]
pub async fn repo_discard(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
    paths: Vec<String>,
) -> CmdResult {
    let (dir, git) = context(&repos, &config, id)?;
    let s = repos.get(id)?;
    blocking(move || {
        let status = s.repo.lock().status()?;
        let untracked: Vec<&String> = paths
            .iter()
            .filter(|p| {
                status
                    .unstaged
                    .iter()
                    .any(|f| &f.path == *p && f.status == FileStatus::Untracked)
            })
            .collect();
        let tracked: Vec<String> = paths
            .iter()
            .filter(|p| !untracked.contains(p))
            .cloned()
            .collect();
        if !tracked.is_empty() {
            git.restore_worktree(&dir, &tracked)?;
        }
        for p in untracked {
            // Deleting a link itself is fine; a linked folder on the way isn't.
            let parent = Path::new(p).parent().and_then(Path::to_str).unwrap_or("");
            if !parent.is_empty() {
                inside_real(&dir, parent)?;
            }
            let full = inside(&dir, p)?;
            std::fs::remove_file(&full)
                .map_err(|e| CommandError::Other(format!("Could not delete {p}: {e}")))?;
        }
        Ok(())
    })
    .await
}

/// `dir/rel`, refusing paths that would leave `dir`.
pub(crate) fn inside(dir: &Path, rel: &str) -> CmdResult<PathBuf> {
    let p = Path::new(rel);
    if p.components().any(|c| !matches!(c, Component::Normal(_))) {
        return Err(CommandError::Other(format!("Refusing to touch {rel}")));
    }
    Ok(dir.join(p))
}

/// [`inside`] for reading, writing or deleting a file: also refuses when the file or a
/// folder on the way is a symbolic link, which could lead outside the repository (a
/// conflicted path can be a link from the other branch).
pub(crate) fn inside_real(dir: &Path, rel: &str) -> CmdResult<PathBuf> {
    let full = inside(dir, rel)?;
    let mut at = dir.to_path_buf();
    for c in Path::new(rel).components() {
        at.push(c);
        if std::fs::symlink_metadata(&at).is_ok_and(|m| m.file_type().is_symlink()) {
            return Err(CommandError::Other(format!(
                "{rel} is (or is inside) a symbolic link: resolve it with Take Ours or Take Theirs."
            )));
        }
    }
    Ok(full)
}

/// Stage, unstage or discard selected lines of one file (whole hunks are all their lines).
#[tauri::command]
pub async fn repo_apply_lines(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
    path: String,
    action: LineAction,
    lines: Vec<LineRef>,
) -> CmdResult {
    let (dir, git) = context(&repos, &config, id)?;
    let s = repos.get(id)?;
    blocking(move || {
        let Some(patch) = s.repo.lock().partial_patch(&path, action, &lines)? else {
            return Err(CommandError::Other(
                "Those lines changed in the meantime. Select them again.".into(),
            ));
        };
        let cached = action != LineAction::Discard;
        let reverse = action != LineAction::Stage;
        git.apply(&dir, &patch, cached, reverse)?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn repo_create_commit(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
    message: String,
    amend: bool,
) -> CmdResult {
    if message.trim().is_empty() {
        return Err(CommandError::Other("Enter a commit message.".into()));
    }
    let (dir, git) = context(&repos, &config, id)?;
    blocking(move || {
        git.commit(&dir, &message, amend)
            .map(drop)
            .map_err(Into::into)
    })
    .await
}

#[tauri::command]
pub async fn repo_head_message(repos: State<'_, Repos>, id: u32) -> CmdResult<String> {
    let s = repos.get(id)?;
    blocking(move || Ok(s.repo.lock().head_message()?)).await
}

/// Messages of your recent commits on the current branch (newest first).
#[tauri::command]
pub async fn repo_recent_messages(repos: State<'_, Repos>, id: u32) -> CmdResult<Vec<String>> {
    let s = repos.get(id)?;
    blocking(move || Ok(s.repo.lock().recent_messages(20)?)).await
}

#[tauri::command]
pub async fn repo_stash_save(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
    message: String,
    include_untracked: bool,
    keep_index: bool,
) -> CmdResult {
    let (dir, git) = context(&repos, &config, id)?;
    blocking(move || Ok(git.stash_push(&dir, &message, include_untracked, keep_index)?)).await
}

#[tauri::command]
pub async fn repo_stash_apply(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
    index: usize,
    oid: String,
    pop: bool,
) -> CmdResult {
    let (dir, git) = context(&repos, &config, id)?;
    blocking(move || Ok(git.stash_apply(&dir, index, &oid, pop)?)).await
}

#[tauri::command]
pub async fn repo_stash_drop(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
    index: usize,
    oid: String,
) -> CmdResult {
    let (dir, git) = context(&repos, &config, id)?;
    blocking(move || Ok(git.stash_drop(&dir, index, &oid)?)).await
}

#[tauri::command]
pub async fn repo_switch_branch(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
    branch: String,
) -> CmdResult {
    let (dir, git) = context(&repos, &config, id)?;
    blocking(move || Ok(git.switch_branch(&dir, &branch)?)).await
}

/// Add a pattern to the repository's top-level `.gitignore`.
#[tauri::command]
pub async fn repo_ignore(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
    pattern: String,
) -> CmdResult {
    let (dir, _) = context(&repos, &config, id)?;
    let pattern = pattern.trim().to_owned();
    if pattern.is_empty() || pattern.contains('\n') {
        return Err(CommandError::Other("Enter one pattern.".into()));
    }
    blocking(move || {
        let file = dir.join(".gitignore");
        let mut text = std::fs::read_to_string(&file).unwrap_or_default();
        if text.lines().any(|l| l.trim() == pattern) {
            return Ok(());
        }
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&pattern);
        text.push('\n');
        std::fs::write(&file, text)
            .map_err(|e| CommandError::Other(format!("Could not write .gitignore: {e}")))
    })
    .await
}

/// Show a file of the repository in Finder, File Explorer or the Linux file manager.
#[tauri::command]
pub async fn repo_reveal(
    repos: State<'_, Repos>,
    config: State<'_, AppConfig>,
    id: u32,
    path: String,
) -> CmdResult {
    let (dir, _) = context(&repos, &config, id)?;
    let full = if path.is_empty() {
        dir
    } else {
        inside(&dir, &path)?
    };
    let exists = full.exists();
    blocking(move || {
        let launches = crate::platform::reveal(crate::platform::CURRENT, &full, exists);
        crate::platform::run(&launches)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::inside;
    use std::path::Path;

    #[test]
    fn paths_stay_inside_the_repository() {
        let d = Path::new("/repo");
        assert_eq!(
            inside(d, "src/a.txt").unwrap(),
            Path::new("/repo/src/a.txt")
        );
        assert!(inside(d, "../etc/passwd").is_err());
        assert!(inside(d, "/etc/passwd").is_err());
        assert!(inside(d, "a/../../b").is_err());
        #[cfg(unix)]
        {
            use super::inside_real;
            let t = tempfile::tempdir().unwrap();
            std::fs::create_dir(t.path().join("real")).unwrap();
            std::os::unix::fs::symlink("/etc", t.path().join("out")).unwrap();
            assert!(inside_real(t.path(), "real/a.txt").is_ok());
            assert!(inside_real(t.path(), "out").is_err());
            assert!(inside_real(t.path(), "out/passwd").is_err());
        }
    }
}
