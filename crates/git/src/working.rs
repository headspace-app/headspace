//! The working copy: what changed, staged and unstaged diffs, and patches for staging,
//! unstaging or discarding single hunks and lines.

use std::collections::HashSet;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::commit::{FileStatus, describe};
use crate::diff::{DiffOptions, FileDiff, LineKind, read_file_diff};
use crate::{Error, Repository, Result};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusFile {
    pub path: String,
    pub old_path: Option<String>,
    pub status: FileStatus,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkingStatus {
    /// Changes in the working copy not yet staged, untracked and conflicted files included.
    pub unstaged: Vec<StatusFile>,
    /// Changes in the index (what the next commit will contain).
    pub staged: Vec<StatusFile>,
}

/// One changed line, identified the way it appears in a diff: a deleted line by its number in
/// the old version, an added line by its number in the new version. Stable across context
/// sizes, so the UI's selection maps onto a freshly computed diff.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LineRef {
    pub kind: LineKind,
    pub line: u32,
}

/// What to do with selected lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LineAction {
    /// Unstaged lines into the index.
    Stage,
    /// Staged lines back out of the index.
    Unstage,
    /// Unstaged lines out of the working copy.
    Discard,
}

/// Which file versions a binary/image read wants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Side {
    Old,
    New,
}

impl Repository {
    /// Re-read the index from disk. libgit2 keeps it cached and only notices changes by file
    /// time and size, which can miss a rewrite by `git` within the same second.
    fn reload_index(&self) -> Result<()> {
        if !self.repo.is_bare() {
            self.repo.index()?.read(true)?;
        }
        Ok(())
    }

    pub fn status(&self) -> Result<WorkingStatus> {
        if self.repo.is_bare() {
            return Ok(WorkingStatus::default());
        }
        self.reload_index()?;
        let mut opts = git2::StatusOptions::new();
        opts.include_untracked(true)
            .recurse_untracked_dirs(true)
            .renames_head_to_index(true)
            .exclude_submodules(false);
        let statuses = self.repo.statuses(Some(&mut opts))?;
        let mut out = WorkingStatus::default();
        for entry in statuses.iter() {
            let s = entry.status();
            let path = entry.path().unwrap_or_default().to_owned();
            if s.is_conflicted() {
                out.unstaged.push(StatusFile {
                    path,
                    old_path: None,
                    status: FileStatus::Conflicted,
                });
                continue;
            }
            if let Some(d) = entry.head_to_index() {
                let (p, old_path, status) = describe(&d);
                out.staged.push(StatusFile {
                    path: p,
                    old_path,
                    status,
                });
            }
            let worktree = s.intersects(
                git2::Status::WT_NEW
                    | git2::Status::WT_MODIFIED
                    | git2::Status::WT_DELETED
                    | git2::Status::WT_TYPECHANGE
                    | git2::Status::WT_RENAMED,
            );
            if worktree {
                let status = if s.contains(git2::Status::WT_NEW) {
                    FileStatus::Untracked
                } else if s.contains(git2::Status::WT_DELETED) {
                    FileStatus::Deleted
                } else if s.contains(git2::Status::WT_TYPECHANGE) {
                    FileStatus::TypeChanged
                } else {
                    FileStatus::Modified
                };
                out.unstaged.push(StatusFile {
                    path: path.clone(),
                    old_path: None,
                    status,
                });
            }
        }
        out.unstaged.sort_by(|a, b| a.path.cmp(&b.path));
        out.staged.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(out)
    }

    /// The diff of one working-copy file: index → working copy (`staged = false`) or
    /// HEAD → index (`staged = true`).
    pub fn working_diff(&self, path: &str, staged: bool, opts: DiffOptions) -> Result<FileDiff> {
        let mut o = git2::DiffOptions::new();
        o.context_lines(opts.context.unwrap_or(u32::MAX / 2))
            .ignore_whitespace(opts.ignore_whitespace)
            .interhunk_lines(0);
        let diff = self.working_git_diff(path, staged, &mut o)?;
        let index = find_path(&diff, path)?;
        read_file_diff(&diff, index, opts)
    }

    fn working_git_diff(
        &self,
        path: &str,
        staged: bool,
        o: &mut git2::DiffOptions,
    ) -> Result<git2::Diff<'_>> {
        self.reload_index()?;
        o.pathspec(path).disable_pathspec_match(true);
        if staged {
            let head = self.head_tree()?;
            let mut diff = self.repo.diff_tree_to_index(head.as_ref(), None, Some(o))?;
            diff.find_similar(Some(git2::DiffFindOptions::new().renames(true)))?;
            Ok(diff)
        } else {
            o.include_untracked(true)
                .show_untracked_content(true)
                .recurse_untracked_dirs(true);
            Ok(self.repo.diff_index_to_workdir(None, Some(o))?)
        }
    }

    fn head_tree(&self) -> Result<Option<git2::Tree<'_>>> {
        match self.repo.head() {
            Ok(h) => Ok(Some(h.peel_to_tree()?)),
            // Unborn branch: everything staged is new.
            Err(e)
                if matches!(
                    e.code(),
                    git2::ErrorCode::UnbornBranch | git2::ErrorCode::NotFound
                ) =>
            {
                Ok(None)
            }
            Err(e) => Err(e.into()),
        }
    }

    /// Bytes of a working-copy file version (images): for unstaged changes the index (old) or
    /// the file on disk (new); for staged changes HEAD (old) or the index (new).
    pub fn working_bytes(&self, path: &str, staged: bool, side: Side) -> Result<Vec<u8>> {
        self.reload_index()?;
        let missing = || Error::NotFound(format!("{path} has no such version"));
        match (staged, side) {
            (false, Side::New) => {
                let workdir = self.repo.workdir().ok_or_else(missing)?;
                Ok(std::fs::read(workdir.join(path))?)
            }
            (false, Side::Old) | (true, Side::New) => {
                let index = self.repo.index()?;
                let entry = index.get_path(Path::new(path), 0).ok_or_else(missing)?;
                Ok(self.repo.find_blob(entry.id)?.content().to_vec())
            }
            (true, Side::Old) => {
                let tree = self.head_tree()?.ok_or_else(missing)?;
                let entry = tree.get_path(Path::new(path)).map_err(|_| missing())?;
                Ok(entry
                    .to_object(&self.repo)?
                    .peel_to_blob()?
                    .content()
                    .to_vec())
            }
        }
    }

    /// A patch with only the selected lines of `path`, for `git apply`. `None` when no
    /// selected line is in the diff any more.
    ///
    /// Stage: from the unstaged diff, applied to the index. Unstage: from the staged diff,
    /// applied to the index in reverse. Discard: from the unstaged diff, applied to the
    /// working copy in reverse. Lines not selected are left out of the change: forward, an
    /// unselected addition is dropped and an unselected deletion becomes context; in
    /// reverse, the other way round.
    pub fn partial_patch(
        &self,
        path: &str,
        action: LineAction,
        lines: &[LineRef],
    ) -> Result<Option<Vec<u8>>> {
        let staged = action == LineAction::Unstage;
        let reverse = action != LineAction::Stage;
        let mut o = git2::DiffOptions::new();
        o.context_lines(3).interhunk_lines(0);
        let diff = self.working_git_diff(path, staged, &mut o)?;
        let index = find_path(&diff, path)?;
        let Some(patch) = git2::Patch::from_diff(&diff, index)? else {
            return Ok(None);
        };
        let delta = patch.delta();
        if delta.flags().is_binary() {
            return Err(Error::Cli(
                "Lines of binary files can't be staged separately.".into(),
            ));
        }
        let selected: HashSet<LineRef> = lines.iter().copied().collect();
        let (_, _, status) = describe(&delta);

        // The hunks' lines, with whether git marked them "\\ No newline at end of file".
        struct Line {
            origin: char,
            key: Option<LineRef>,
            content: Vec<u8>,
            no_newline: bool,
        }
        let mut hunk_lines: Vec<(u32, u32, Vec<Line>)> = Vec::new();
        for h in 0..patch.num_hunks() {
            let (hunk, n) = patch.hunk(h)?;
            let mut lines: Vec<Line> = Vec::new();
            for l in 0..n {
                let line = patch.line_in_hunk(h, l)?;
                match line.origin() {
                    '=' | '>' | '<' => {
                        if let Some(last) = lines.last_mut() {
                            last.no_newline = true;
                        }
                    }
                    o @ (' ' | '+' | '-') => lines.push(Line {
                        origin: o,
                        key: match o {
                            '+' => line.new_lineno().map(|n| LineRef {
                                kind: LineKind::Added,
                                line: n,
                            }),
                            '-' => line.old_lineno().map(|n| LineRef {
                                kind: LineKind::Deleted,
                                line: n,
                            }),
                            _ => None,
                        },
                        content: line.content().to_vec(),
                        no_newline: false,
                    }),
                    _ => {}
                }
            }
            hunk_lines.push((hunk.old_start(), hunk.new_start(), lines));
        }

        // An unselected line kept as context can't be the side's last line without a newline
        // when selected lines come after it: they would be glued onto it. Take the change
        // to that line (it and its counterpart on the other side) along.
        let mut selected = selected;
        // The side being patched: its unselected lines stay as context.
        let kept = if reverse { '+' } else { '-' };
        for (_, _, lines) in &hunk_lines {
            for (i, l) in lines.iter().enumerate() {
                let unselected = l.key.is_some_and(|k| !selected.contains(&k));
                if l.origin != kept || !l.no_newline || !unselected {
                    continue;
                }
                let later = lines[i + 1..]
                    .iter()
                    .any(|x| x.key.is_some_and(|k| selected.contains(&k)));
                if !later {
                    continue;
                }
                selected.insert(l.key.expect("checked"));
                let other = if kept == '-' { '+' } else { '-' };
                let trim = |c: &[u8]| c.strip_suffix(b"\n").unwrap_or(c).to_vec();
                if let Some(k) = lines
                    .iter()
                    .filter(|x| x.origin == other && x.key.is_some_and(|k| !selected.contains(&k)))
                    .find(|x| trim(&x.content) == trim(&l.content))
                    .and_then(|x| x.key)
                {
                    selected.insert(k);
                }
            }
        }

        let mut hunks: Vec<u8> = Vec::new();
        let mut all_selected = true;
        let mut any_selected = false;
        for (old_start, new_start, lines) in &hunk_lines {
            let mut body: Vec<u8> = Vec::new();
            let mut hunk_selected = false;
            for l in lines {
                let written = match (l.origin, l.key) {
                    (' ', _) => Some(' '),
                    (o, Some(k)) if selected.contains(&k) => {
                        hunk_selected = true;
                        Some(o)
                    }
                    (o, _) => {
                        all_selected = false;
                        // The unselected line keeps the state of the side being patched.
                        (o == kept).then_some(' ')
                    }
                };
                if let Some(o) = written {
                    push_line(&mut body, o, &l.content);
                    if l.no_newline {
                        body.extend_from_slice(b"\\ No newline at end of file\n");
                    }
                }
            }
            if hunk_selected {
                any_selected = true;
                // Counts are recomputed by `git apply --recount`.
                hunks
                    .extend_from_slice(format!("@@ -{old_start},0 +{new_start},0 @@\n").as_bytes());
                hunks.extend_from_slice(&body);
            }
        }
        if !any_selected {
            return Ok(None);
        }

        let (a, b) = (
            quote_path(&format!("a/{path}")),
            quote_path(&format!("b/{path}")),
        );
        let mut out = format!("diff --git {a} {b}\n");
        let new_file = matches!(status, FileStatus::Added | FileStatus::Untracked);
        let deleted = status == FileStatus::Deleted;
        let mode = format!("{:o}", u32::from(delta.new_file().mode()).max(0o100644));
        if new_file && (!reverse || all_selected) {
            // Staging part of a new file creates it in the index with just those lines.
            out.push_str(&format!("new file mode {mode}\n--- /dev/null\n+++ {b}\n"));
        } else if deleted && all_selected {
            let old_mode = format!("{:o}", u32::from(delta.old_file().mode()));
            out.push_str(&format!(
                "deleted file mode {old_mode}\n--- {a}\n+++ /dev/null\n"
            ));
        } else if new_file || deleted {
            return Err(Error::Cli(
                "Only whole new or deleted files can be unstaged or discarded.".into(),
            ));
        } else {
            out.push_str(&format!("--- {a}\n+++ {b}\n"));
        }
        let mut out = out.into_bytes();
        out.extend_from_slice(&hunks);
        Ok(Some(out))
    }

    /// The HEAD commit's message (for amending).
    pub fn head_message(&self) -> Result<String> {
        let head = self.repo.head()?.peel_to_commit()?;
        Ok(head.message().unwrap_or_default().trim_end().to_owned())
    }

    /// Messages of your recent commits on the current branch, newest first, without repeats
    /// or merges: the commits whose author email is `user.email` (any author when it isn't
    /// set). Looks back over at most 500 commits.
    pub fn recent_messages(&self, limit: usize) -> Result<Vec<String>> {
        let Ok(head) = self.repo.head().and_then(|h| h.peel_to_commit()) else {
            return Ok(Vec::new());
        };
        let me = self
            .repo
            .config()
            .ok()
            .and_then(|c| c.get_string("user.email").ok())
            .map(|e| e.to_lowercase());
        let mut walk = self.repo.revwalk()?;
        walk.push(head.id())?;
        walk.simplify_first_parent()?;
        let mut seen = std::collections::HashSet::new();
        let mut out = Vec::new();
        for oid in walk.take(500) {
            let c = self.repo.find_commit(oid?)?;
            if c.parent_count() > 1 {
                continue;
            }
            let author = c.author();
            let mine = match (&me, author.email()) {
                (Some(me), Ok(e)) => e.to_lowercase() == *me,
                (Some(_), _) => false,
                (None, _) => true,
            };
            let message = c.message().unwrap_or_default().trim_end().to_owned();
            if mine && !message.is_empty() && seen.insert(message.clone()) {
                out.push(message);
                if out.len() == limit {
                    break;
                }
            }
        }
        Ok(out)
    }
}

fn push_line(out: &mut Vec<u8>, origin: char, text: &[u8]) {
    out.push(origin as u8);
    out.extend_from_slice(text);
    if !text.ends_with(b"\n") {
        out.push(b'\n');
    }
}

/// A path for a patch header: as is, or C-quoted when git would quote it (control
/// characters, `"` and `\\`); other bytes go through unchanged.
fn quote_path(p: &str) -> String {
    if !p
        .chars()
        .any(|c| c.is_ascii_control() || c == '"' || c == '\\')
    {
        return p.to_owned();
    }
    let mut out = String::from("\"");
    for c in p.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            c if c.is_ascii_control() => out.push_str(&format!("\\{:03o}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn find_path(diff: &git2::Diff, path: &str) -> Result<usize> {
    diff.deltas()
        .position(|d| describe(&d).0 == path)
        .ok_or_else(|| Error::NotFound(format!("{path} has no changes")))
}
