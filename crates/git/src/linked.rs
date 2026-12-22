//! Submodules and worktrees: repositories linked to this one. All through the git CLI, so
//! clones and checkouts use the user's credentials, hooks and config.

use std::path::Path;

use serde::Deserialize;

use crate::cli::Git;
use crate::ops::{Progress, arg};
use crate::{Error, Result};

/// What a new worktree checks out.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum WorktreeCheckout {
    /// An existing local branch (not checked out elsewhere).
    Branch { name: String },
    /// A new branch starting at `start`.
    NewBranch { name: String, start: String },
    /// A commit, detached.
    Detached { rev: String },
}

impl Git {
    // ---- Submodules

    /// Clone missing submodules and check all of them (or the one at `path`) out at the
    /// commits the repository records; `recursive` also goes into their submodules.
    pub fn submodule_update(
        &self,
        dir: &Path,
        path: Option<&str>,
        recursive: bool,
        p: Progress,
    ) -> Result<()> {
        let mut args = vec!["submodule", "update", "--init", "--progress"];
        if recursive {
            args.push("--recursive");
        }
        if let Some(path) = path {
            args.extend(["--", arg(path, "submodule path")?]);
        }
        self.run_progress(Some(dir), &args, p.line, p.started)
            .map(drop)
    }

    /// Add the repository at `url` as a submodule at `path`.
    pub fn submodule_add(&self, dir: &Path, url: &str, path: &str, p: Progress) -> Result<()> {
        let args = [
            "submodule",
            "add",
            "--progress",
            "--",
            arg(url.trim(), "URL")?,
            arg(path.trim(), "submodule path")?,
        ];
        self.run_progress(Some(dir), &args, p.line, p.started)
            .map(drop)
    }

    /// Copy the URLs in .gitmodules to the submodules' config (after a URL changed).
    pub fn submodule_sync(&self, dir: &Path) -> Result<()> {
        self.run(dir, &["submodule", "sync", "--recursive"], None)
            .map(drop)
    }

    /// Remove a submodule: unregister it, delete its folder and its .gitmodules entry (the
    /// change is staged, ready to commit).
    pub fn submodule_remove(&self, dir: &Path, path: &str) -> Result<()> {
        let path = arg(path, "submodule path")?;
        self.run(dir, &["submodule", "deinit", "-f", "--", path], None)?;
        self.run(dir, &["rm", "-f", "--", path], None).map(drop)
    }

    // ---- Worktrees

    pub fn worktree_add(&self, dir: &Path, path: &str, checkout: &WorktreeCheckout) -> Result<()> {
        let path = arg(path.trim(), "folder")?;
        let mut args = vec!["worktree", "add"];
        match checkout {
            WorktreeCheckout::Branch { name } => args.extend([path, arg(name, "branch")?]),
            WorktreeCheckout::NewBranch { name, start } => args.extend([
                "-b",
                arg(name.trim(), "branch name")?,
                path,
                arg(start, "start point")?,
            ]),
            WorktreeCheckout::Detached { rev } => {
                args.extend(["--detach", path, arg(rev, "revision")?])
            }
        }
        self.run(dir, &args, None).map(drop)
    }

    /// Remove a worktree and its folder; `force` also discards its uncommitted changes.
    pub fn worktree_remove(&self, dir: &Path, path: &str, force: bool) -> Result<()> {
        let mut args = vec!["worktree", "remove"];
        if force {
            args.push("--force");
        }
        args.push(arg(path, "worktree")?);
        self.run(dir, &args, None).map(drop)
    }

    /// Forget worktrees whose folders are gone.
    pub fn worktree_prune(&self, dir: &Path) -> Result<()> {
        self.run(dir, &["worktree", "prune"], None).map(drop)
    }

    /// Lock a worktree (prune and remove leave it alone, e.g. on a removable disk) or unlock it.
    pub fn worktree_lock(&self, dir: &Path, path: &str, lock: bool) -> Result<()> {
        let verb = if lock { "lock" } else { "unlock" };
        self.run(dir, &["worktree", verb, arg(path, "worktree")?], None)
            .map(drop)
    }
}

/// A folder name for a new worktree next to the repository: `<repo>-<branch>`, with the
/// branch's slashes made dashes.
pub fn worktree_folder(repo_dir: &Path, branch: &str) -> Result<std::path::PathBuf> {
    let name = repo_dir
        .file_name()
        .ok_or_else(|| Error::Cli("The repository has no folder name.".into()))?
        .to_string_lossy();
    let parent = repo_dir.parent().unwrap_or(repo_dir);
    let slug: String = branch
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '.' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    Ok(parent.join(format!("{name}-{}", slug.trim_matches('-'))))
}
