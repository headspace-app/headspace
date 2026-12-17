//! One commit: its metadata and the files it changed.

use serde::Serialize;

use crate::history::RefLabel;
use crate::{Repository, Result};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Signature {
    pub name: String,
    pub email: String,
    /// Seconds since the epoch.
    pub time: i64,
    /// Offset from UTC in minutes, as recorded in the commit.
    pub offset_minutes: i32,
}

impl From<git2::Signature<'_>> for Signature {
    fn from(s: git2::Signature<'_>) -> Self {
        Self {
            name: s.name().unwrap_or_default().to_owned(),
            email: s.email().unwrap_or_default().to_owned(),
            time: s.when().seconds(),
            offset_minutes: s.when().offset_minutes(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitDetails {
    pub oid: String,
    pub parents: Vec<String>,
    pub author: Signature,
    pub committer: Signature,
    pub summary: String,
    /// The message after the subject line, trimmed.
    pub body: String,
    pub refs: Vec<RefLabel>,
    pub files: Vec<FileChange>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FileStatus {
    Added,
    Modified,
    Deleted,
    Renamed,
    Copied,
    TypeChanged,
    /// Not tracked by Git yet (working copy only).
    Untracked,
    /// Unmerged after a merge, rebase or cherry-pick (working copy only).
    Conflicted,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileChange {
    pub path: String,
    /// Previous path, for renames and copies.
    pub old_path: Option<String>,
    pub status: FileStatus,
    pub additions: usize,
    pub deletions: usize,
    pub binary: bool,
}

impl Repository {
    /// Metadata and changed files of a commit (compared with its first parent).
    pub fn commit_details(&self, oid: &str, refs: Vec<RefLabel>) -> Result<CommitDetails> {
        let commit = self.repo.find_commit(Self::oid(oid)?)?;
        let message = commit.message().unwrap_or_default();
        let (summary, body) = split_message(message);
        Ok(CommitDetails {
            oid: commit.id().to_string(),
            parents: commit.parent_ids().map(|p| p.to_string()).collect(),
            author: commit.author().into(),
            committer: commit.committer().into(),
            summary,
            body,
            refs,
            files: self.commit_files(&commit)?,
        })
    }

    fn commit_files(&self, commit: &git2::Commit) -> Result<Vec<FileChange>> {
        let diff = self.commit_diff(commit, &mut git2::DiffOptions::new())?;
        let mut out = Vec::with_capacity(diff.deltas().len());
        for (i, delta) in diff.deltas().enumerate() {
            let (additions, deletions) = match git2::Patch::from_diff(&diff, i)? {
                Some(p) => {
                    let (_, a, d) = p.line_stats()?;
                    (a, d)
                }
                None => (0, 0),
            };
            let (path, old_path, status) = describe(&delta);
            out.push(FileChange {
                path,
                old_path,
                status,
                additions,
                deletions,
                binary: delta.flags().is_binary(),
            });
        }
        out.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(out)
    }

    /// The commit's changes against its first parent (or an empty tree for a root commit),
    /// with renames detected.
    pub(crate) fn commit_diff(
        &self,
        commit: &git2::Commit,
        opts: &mut git2::DiffOptions,
    ) -> Result<git2::Diff<'_>> {
        let new_tree = commit.tree()?;
        let old_tree = match commit.parent(0) {
            Ok(p) => Some(p.tree()?),
            Err(_) => None,
        };
        let mut diff =
            self.repo
                .diff_tree_to_tree(old_tree.as_ref(), Some(&new_tree), Some(opts))?;
        diff.find_similar(Some(git2::DiffFindOptions::new().renames(true)))?;
        Ok(diff)
    }
}

pub(crate) fn describe(delta: &git2::DiffDelta) -> (String, Option<String>, FileStatus) {
    let path_of = |f: git2::DiffFile| f.path().map(|p| p.to_string_lossy().into_owned());
    let new = path_of(delta.new_file());
    let old = path_of(delta.old_file());
    let status = match delta.status() {
        git2::Delta::Added => FileStatus::Added,
        git2::Delta::Untracked => FileStatus::Untracked,
        git2::Delta::Conflicted => FileStatus::Conflicted,
        git2::Delta::Deleted => FileStatus::Deleted,
        git2::Delta::Renamed => FileStatus::Renamed,
        git2::Delta::Copied => FileStatus::Copied,
        git2::Delta::Typechange => FileStatus::TypeChanged,
        _ => FileStatus::Modified,
    };
    let path = new.clone().or(old.clone()).unwrap_or_default();
    let old_path = matches!(status, FileStatus::Renamed | FileStatus::Copied)
        .then_some(old)
        .flatten();
    (path, old_path, status)
}

fn split_message(message: &str) -> (String, String) {
    let message = message.trim();
    match message.split_once('\n') {
        Some((subject, rest)) => (subject.trim().to_owned(), rest.trim().to_owned()),
        None => (message.to_owned(), String::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::split_message;

    #[test]
    fn splits_subject_and_body() {
        assert_eq!(
            split_message("Fix bug\n\nLonger text.\nMore.\n"),
            ("Fix bug".into(), "Longer text.\nMore.".into())
        );
        assert_eq!(
            split_message("Only subject\n"),
            ("Only subject".into(), String::new())
        );
    }
}
