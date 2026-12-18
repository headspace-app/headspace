//! Repository access for Headspace.
//!
//! Reading (history, refs, diffs, trees, status) uses libgit2 through `git2`. Anything that
//! changes a repository or talks to a remote runs the user's `git` executable (see [`cli`]),
//! so hooks, credential helpers and signing behave exactly as in a terminal.
//!
//! All types sent to the UI serialize with camelCase fields; object ids are hex strings.

pub mod cli;
mod commit;
mod diff;
mod history;
mod ops;
mod refs;
mod tree;
mod working;

use std::path::{Path, PathBuf};

use serde::Serialize;

pub use commit::{CommitDetails, FileChange, FileStatus, Signature};
pub use diff::{DiffLine, DiffOptions, FileDiff, Hunk, LineKind, word_ranges};
pub use history::{CommitSummary, History, RefLabel, RefLabelKind};
pub use ops::{ConflictSides, MergeMode, Operation, Progress, PullMode, PushOptions, SideChange};
pub use refs::{
    BranchRef, LastCommit, Refs, RemoteBranch, RemoteRefs, Stash, Submodule, Tag, Worktree,
};
pub use tree::{Blob, BlobContent};
pub use working::{LineAction, LineRef, Side, StatusFile, WorkingStatus};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{}", .0.message())]
    Git(#[from] git2::Error),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    NotFound(String),
    #[error("{0}")]
    Cli(String),
}

pub type Result<T> = std::result::Result<T, Error>;

/// An open repository. Not `Sync`: keep it behind a mutex and use it from blocking threads.
pub struct Repository {
    pub(crate) repo: git2::Repository,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoInfo {
    /// The working directory (the `.git` directory for bare repositories).
    pub path: PathBuf,
    pub git_dir: PathBuf,
    /// Folder name, shown in tabs.
    pub name: String,
    pub bare: bool,
    pub head: Head,
    /// `clean`, `merge`, `rebase`, `cherry-pick`, `revert`, `bisect`, …
    pub state: &'static str,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Head {
    /// Current branch, `None` when detached or unborn.
    pub branch: Option<String>,
    pub oid: Option<String>,
    pub detached: bool,
    /// No commits yet.
    pub unborn: bool,
    pub upstream: Option<String>,
    pub ahead: usize,
    pub behind: usize,
}

impl Repository {
    /// Open the repository containing `path` (it may be a subdirectory).
    pub fn open(path: &Path) -> Result<Self> {
        let repo = git2::Repository::discover(path).map_err(|e| {
            if e.code() == git2::ErrorCode::NotFound {
                Error::NotFound(format!("{} is not inside a Git repository", path.display()))
            } else {
                e.into()
            }
        })?;
        Ok(Self { repo })
    }

    pub fn workdir(&self) -> PathBuf {
        self.repo
            .workdir()
            .unwrap_or_else(|| self.repo.path())
            .to_path_buf()
    }

    pub fn git_dir(&self) -> PathBuf {
        self.repo.path().to_path_buf()
    }

    pub fn info(&self) -> Result<RepoInfo> {
        let path = self.workdir();
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().trim_end_matches(".git").to_string())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| path.display().to_string());
        Ok(RepoInfo {
            git_dir: self.git_dir(),
            name,
            path,
            bare: self.repo.is_bare(),
            head: self.head()?,
            state: state_name(self.repo.state()),
        })
    }

    fn head(&self) -> Result<Head> {
        let unborn = self.repo.head().is_err();
        let detached = self.repo.head_detached().unwrap_or(false);
        let mut head = Head {
            branch: None,
            oid: None,
            detached,
            unborn,
            upstream: None,
            ahead: 0,
            behind: 0,
        };
        if unborn {
            // Unborn branch: HEAD names it but nothing points there yet.
            if let Ok(r) = self.repo.find_reference("HEAD")
                && let Ok(Some(t)) = r.symbolic_target()
            {
                head.branch = t.strip_prefix("refs/heads/").map(str::to_owned);
            }
            return Ok(head);
        }
        let r = self.repo.head()?;
        head.oid = r.target().map(|o| o.to_string());
        if !detached && r.is_branch() {
            head.branch = r.shorthand().ok().map(str::to_owned);
            let branch = git2::Branch::wrap(r);
            if let Ok(up) = branch.upstream() {
                head.upstream = up.name().ok().flatten().map(str::to_owned);
                if let (Some(l), Some(u)) = (branch.get().target(), up.get().target()) {
                    (head.ahead, head.behind) = self.repo.graph_ahead_behind(l, u)?;
                }
            }
        }
        Ok(head)
    }

    /// Number of changed files in the working copy and index (untracked included).
    pub fn change_count(&self) -> Result<usize> {
        if self.repo.is_bare() {
            return Ok(0);
        }
        let s = self.status()?;
        let mut paths: std::collections::HashSet<&str> =
            s.unstaged.iter().map(|f| f.path.as_str()).collect();
        paths.extend(s.staged.iter().map(|f| f.path.as_str()));
        Ok(paths.len())
    }

    pub(crate) fn oid(s: &str) -> Result<git2::Oid> {
        git2::Oid::from_str(s).map_err(|_| Error::NotFound(format!("not a commit id: {s}")))
    }
}

pub(crate) fn state_name(s: git2::RepositoryState) -> &'static str {
    use git2::RepositoryState::*;
    match s {
        Clean => "clean",
        Merge => "merge",
        Revert | RevertSequence => "revert",
        CherryPick | CherryPickSequence => "cherry-pick",
        Bisect => "bisect",
        Rebase | RebaseInteractive | RebaseMerge => "rebase",
        ApplyMailbox | ApplyMailboxOrRebase => "am",
    }
}
