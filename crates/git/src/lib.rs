//! Repository access for Headspace.
//!
//! Reading (history, refs, diffs, trees, status) uses libgit2 through `git2`. Anything that
//! changes a repository or talks to a remote runs the user's `git` executable (see [`cli`]),
//! so hooks, credential helpers and signing behave exactly as in a terminal.
//!
//! All types sent to the UI serialize with camelCase fields; object ids are hex strings.

mod case;
pub mod cli;
mod commit;
mod diff;
mod flow;
mod history;
mod inspect;
mod lfs;
mod linked;
mod ops;
mod refs;
mod rewrite;
mod summary;
mod tree;
mod working;

use std::path::{Path, PathBuf};

use serde::Serialize;

pub use case::{CaseProblems, CaseRename, disk_case};
pub use commit::{CommitDetails, FileChange, FileStatus, Signature};
pub use diff::{DiffLine, DiffOptions, FileDiff, Hunk, LfsChange, LineKind, word_ranges};
pub use flow::{FlowConfig, FlowKind, FlowOutcome};
pub use history::{CommitSummary, Contributor, History, RefLabel, RefLabelKind, WEEKS};
pub use inspect::{Blame, BlameCommit, BlameLine, BlamePrevious, FileRevision};
pub use lfs::{LfsInfo, LfsLock, LfsPointer, lfs_pointer};
pub use linked::{WorktreeCheckout, worktree_folder};
pub use ops::{
    ConflictSides, MergeMode, Operation, Progress, PullMode, PullSource, PushOptions, SideChange,
    both_path,
};
pub use refs::{
    BranchRef, LastCommit, Refs, RemoteBranch, RemoteRefs, Stash, Submodule, SubmoduleState, Tag,
    Worktree,
};
pub use rewrite::{PlanCommit, RebaseAction, RebasePlan, RebaseStep, ResetMode};
pub use summary::{FileType, MONTHS, Statistics, Summary, find_repositories};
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
        // On a case-insensitive disk `~/code/App` also opens `~/Code/app`: use the names on
        // disk, so it is the same repository wherever its path is compared or remembered.
        let path = &if cfg!(any(target_os = "macos", windows)) {
            disk_case(path)
        } else {
            path.to_path_buf()
        };
        let repo = git2::Repository::discover(path).map_err(|e| {
            if e.code() == git2::ErrorCode::NotFound {
                Error::NotFound(format!("{} is not inside a Git repository", path.display()))
            } else {
                e.into()
            }
        })?;
        Ok(Self { repo })
    }

    /// Whether git ignores this path (relative to the working directory); paths inside an
    /// ignored folder are ignored too.
    pub fn is_ignored(&self, rel: &Path) -> bool {
        self.repo.is_path_ignored(rel).unwrap_or(false)
    }

    pub fn workdir(&self) -> PathBuf {
        native_path(self.repo.workdir().unwrap_or_else(|| self.repo.path()))
    }

    pub fn git_dir(&self) -> PathBuf {
        native_path(self.repo.path())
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

/// libgit2 writes paths with `/` and a trailing slash (`C:/repo/`); on Windows give them
/// the native form (`C:\repo`) for display, Explorer and comparisons.
fn native_path(p: &Path) -> PathBuf {
    if cfg!(windows) {
        windows_path(&p.to_string_lossy()).into()
    } else {
        p.to_path_buf()
    }
}

fn windows_path(s: &str) -> String {
    let mut s = s.replace('/', "\\");
    // Keep the root of a drive (`C:\\`) and of a share.
    while s.ends_with('\\')
        && !(s.len() == 3 && s.as_bytes()[1] == b':')
        && s.trim_end_matches('\\').len() > 1
    {
        s.pop();
    }
    s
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

#[cfg(test)]
mod path_tests {
    #[test]
    fn windows_paths() {
        assert_eq!(
            super::windows_path("C:/Users/me/repo/"),
            r"C:\Users\me\repo"
        );
        assert_eq!(super::windows_path("C:/repo/.git/"), r"C:\repo\.git");
        assert_eq!(super::windows_path("C:/"), r"C:\");
        assert_eq!(
            super::windows_path("//server/share/repo/"),
            r"\\server\share\repo"
        );
    }
}
