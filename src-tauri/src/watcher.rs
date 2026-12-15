//! Watches an open repository and tells the UI what changed: refs (branches, HEAD, index)
//! or working-copy files. Events are debounced so a checkout or build sends one update.

use std::path::{Path, PathBuf};
use std::time::Duration;

use notify_debouncer_mini::notify::{RecommendedWatcher, RecursiveMode};
use notify_debouncer_mini::{DebounceEventResult, DebouncedEventBatch, Debouncer, new_debouncer};
use serde::Serialize;
use tauri::{AppHandle, Emitter};

const DEBOUNCE: Duration = Duration::from_millis(300);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoChanged {
    pub id: u32,
    /// Branches, tags or HEAD changed: reload refs and history.
    pub refs: bool,
    /// Working-copy files changed: reload the change count.
    pub files: bool,
}

pub type RepoWatcher = Debouncer<RecommendedWatcher>;

pub fn watch(app: AppHandle, id: u32, workdir: &Path, git_dir: &Path) -> Option<RepoWatcher> {
    let git_dir: PathBuf = git_dir
        .canonicalize()
        .unwrap_or_else(|_| git_dir.to_owned());
    let git_dir_for_events = git_dir.clone();
    let handler = move |res: DebounceEventResult| {
        let (mut refs, mut files) = (false, false);
        let events = match res {
            Ok(DebouncedEventBatch::Events(events)) => events,
            // Events were missed: refresh everything.
            Ok(DebouncedEventBatch::Rescan) => {
                (refs, files) = (true, true);
                Vec::new()
            }
            Ok(_) | Err(_) => return,
        };
        for e in events {
            let path = e.path.canonicalize().unwrap_or(e.path);
            match classify(&path, &git_dir_for_events) {
                Change::Refs => refs = true,
                Change::Files => files = true,
                Change::Ignore => {}
            }
        }
        if refs || files {
            let _ = app.emit(
                "repo-changed",
                RepoChanged {
                    id,
                    refs,
                    // A ref change (commit, checkout) changes the working copy's status too.
                    files: files || refs,
                },
            );
        }
    };
    let mut debouncer = match new_debouncer(DEBOUNCE, handler) {
        Ok(d) => d,
        Err(e) => {
            tracing::warn!(error = %e, "file watcher unavailable");
            return None;
        }
    };
    let watcher = debouncer.watcher();
    if let Err(e) = watcher.watch(workdir, RecursiveMode::Recursive) {
        tracing::warn!(error = %e, path = %workdir.display(), "could not watch repository");
        return None;
    }
    // Linked worktrees and separate git dirs live outside the working copy.
    if !git_dir.starts_with(
        workdir
            .canonicalize()
            .unwrap_or_else(|_| workdir.to_owned()),
    ) && let Err(e) = watcher.watch(&git_dir, RecursiveMode::Recursive)
    {
        tracing::warn!(error = %e, "could not watch git directory");
    }
    Some(debouncer)
}

#[derive(Debug, PartialEq)]
enum Change {
    Refs,
    Files,
    Ignore,
}

fn classify(path: &Path, git_dir: &Path) -> Change {
    let Ok(rel) = path.strip_prefix(git_dir) else {
        return Change::Files;
    };
    let first = rel
        .components()
        .next()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .unwrap_or_default();
    match first.as_str() {
        // Object writes and logs follow a ref change that is reported on its own.
        "objects" | "logs" | "hooks" | "info" | "lfs" => Change::Ignore,
        name if name.ends_with(".lock") => Change::Ignore,
        // Staging changes status, not history: no need to rebuild the commit list.
        "index" => Change::Files,
        _ => Change::Refs,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_paths() {
        let g = Path::new("/r/.git");
        assert_eq!(classify(Path::new("/r/src/main.rs"), g), Change::Files);
        assert_eq!(classify(Path::new("/r/.git/HEAD"), g), Change::Refs);
        assert_eq!(
            classify(Path::new("/r/.git/refs/heads/main"), g),
            Change::Refs
        );
        assert_eq!(classify(Path::new("/r/.git/index"), g), Change::Files);
        assert_eq!(
            classify(Path::new("/r/.git/objects/ab/cdef"), g),
            Change::Ignore
        );
        assert_eq!(classify(Path::new("/r/.git/index.lock"), g), Change::Ignore);
    }
}
