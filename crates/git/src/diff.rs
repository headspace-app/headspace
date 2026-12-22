//! The diff of one file in a commit, with changed words marked inside changed lines.

use serde::{Deserialize, Serialize};

use crate::commit::{FileStatus, describe};
use crate::{Error, Repository, Result};

/// Files with more diff lines than this are not shown inline (the UI offers to load them).
const MAX_LINES: usize = 20_000;

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DiffOptions {
    /// Unchanged lines around each change. `None` shows the entire file.
    pub context: Option<u32>,
    pub ignore_whitespace: bool,
    /// Load even past the size limit.
    pub force: bool,
}

impl Default for DiffOptions {
    fn default() -> Self {
        Self {
            context: Some(3),
            ignore_whitespace: false,
            force: false,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileDiff {
    pub path: String,
    pub old_path: Option<String>,
    pub status: FileStatus,
    pub binary: bool,
    /// Image formats the UI can show side by side.
    pub image: bool,
    /// Too many lines; `hunks` is empty until loaded with `force`.
    pub too_large: bool,
    pub hunks: Vec<Hunk>,
    /// A Git LFS pointer file: the large file's old and new versions (`None` on a side
    /// that isn't a pointer, e.g. a file newly tracked with LFS).
    pub lfs: Option<LfsChange>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LfsChange {
    pub old: Option<crate::LfsPointer>,
    pub new: Option<crate::LfsPointer>,
}

/// The LFS pointers on each side of a file's diff lines (a pointer is a few lines, so the
/// whole file is always in the diff).
pub(crate) fn lfs_change(hunks: &[Hunk]) -> Option<LfsChange> {
    if hunks.iter().map(|h| h.lines.len()).sum::<usize>() > 12 {
        return None;
    }
    let side = |keep: LineKind| {
        let text: String = hunks
            .iter()
            .flat_map(|h| &h.lines)
            .filter(|l| l.kind == LineKind::Context || l.kind == keep)
            .map(|l| format!("{}\n", l.text))
            .collect();
        crate::lfs_pointer(text.as_bytes())
    };
    let change = LfsChange {
        old: side(LineKind::Deleted),
        new: side(LineKind::Added),
    };
    (change.old.is_some() || change.new.is_some()).then_some(change)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hunk {
    /// The `@@ -a,b +c,d @@ context` line.
    pub header: String,
    pub old_start: u32,
    pub old_lines: u32,
    pub new_start: u32,
    pub new_lines: u32,
    pub lines: Vec<DiffLine>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LineKind {
    Context,
    Added,
    Deleted,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffLine {
    pub kind: LineKind,
    pub old: Option<u32>,
    pub new: Option<u32>,
    /// Line text without its line ending.
    pub text: String,
    /// Changed ranges within `text` as `[start, end)` UTF-16 offsets (JavaScript string
    /// indices); empty when the whole line is new or nothing pairs with it.
    pub changes: Vec<(u32, u32)>,
    /// The file has no newline at the end after this line.
    pub no_newline: bool,
}

/// `[start, end)` in UTF-16 code units.
pub type Range = (u32, u32);

const IMAGE_EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "bmp", "webp", "ico", "svg", "tif", "tiff", "heic", "avif",
];

pub(crate) fn is_image(path: &str) -> bool {
    path.rsplit_once('.')
        .is_some_and(|(_, ext)| IMAGE_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()))
}

impl Repository {
    pub fn file_diff(&self, oid: &str, path: &str, opts: DiffOptions) -> Result<FileDiff> {
        let commit = self.repo.find_commit(Self::oid(oid)?)?;
        let mut o = git2::DiffOptions::new();
        o.context_lines(opts.context.unwrap_or(u32::MAX / 2))
            .ignore_whitespace(opts.ignore_whitespace)
            .interhunk_lines(0);
        let diff = self.commit_diff(&commit, &mut o)?;
        let (index, _) = diff
            .deltas()
            .enumerate()
            .find(|(_, d)| describe(d).0 == path)
            .ok_or_else(|| Error::NotFound(format!("{path} is not changed in this commit")))?;
        read_file_diff(&diff, index, opts)
    }

    /// [`Repository::file_diff`] for a file whose old name (when renamed) is known from the
    /// commit's file list: only that file is compared, not the whole commit.
    pub fn file_diff_of(
        &self,
        oid: &str,
        path: &str,
        old_path: Option<&str>,
        opts: DiffOptions,
    ) -> Result<FileDiff> {
        let commit = self.repo.find_commit(Self::oid(oid)?)?;
        let mut o = git2::DiffOptions::new();
        o.context_lines(opts.context.unwrap_or(u32::MAX / 2))
            .ignore_whitespace(opts.ignore_whitespace)
            .interhunk_lines(0)
            .disable_pathspec_match(true)
            .pathspec(path);
        if let Some(old) = old_path {
            o.pathspec(old);
        }
        let diff = self.commit_diff(&commit, &mut o)?;
        let (index, _) = diff
            .deltas()
            .enumerate()
            .find(|(_, d)| describe(d).0 == path)
            .ok_or_else(|| Error::NotFound(format!("{path} is not changed in this commit")))?;
        read_file_diff(&diff, index, opts)
    }
}

/// The diff of the file at `index` in `diff`, as shown in the UI.
pub(crate) fn read_file_diff(
    diff: &git2::Diff,
    index: usize,
    opts: DiffOptions,
) -> Result<FileDiff> {
    let delta = diff
        .get_delta(index)
        .ok_or_else(|| Error::NotFound("the file is no longer changed".into()))?;
    let (path, old_path, status) = describe(&delta);
    let mut out = FileDiff {
        image: is_image(&path),
        binary: delta.flags().is_binary(),
        path,
        old_path,
        status,
        too_large: false,
        hunks: Vec::new(),
        lfs: None,
    };
    let Some(patch) = git2::Patch::from_diff(diff, index)? else {
        return Ok(out);
    };
    // libgit2 only knows a file is binary once it has looked at the content.
    out.binary |= patch.delta().flags().is_binary();
    if out.binary {
        return Ok(out);
    }
    let total: usize = (0..patch.num_hunks())
        .map(|h| patch.num_lines_in_hunk(h).unwrap_or(0))
        .sum();
    if total > MAX_LINES && !opts.force {
        out.too_large = true;
        return Ok(out);
    }
    for h in 0..patch.num_hunks() {
        let (hunk, n) = patch.hunk(h)?;
        let mut lines: Vec<DiffLine> = Vec::with_capacity(n);
        for l in 0..n {
            let line = patch.line_in_hunk(h, l)?;
            let kind = match line.origin() {
                '+' => LineKind::Added,
                '-' => LineKind::Deleted,
                ' ' => LineKind::Context,
                // "\ No newline at end of file" markers belong to the previous line.
                '=' | '>' | '<' => {
                    if let Some(prev) = lines.last_mut() {
                        prev.no_newline = true;
                    }
                    continue;
                }
                _ => continue,
            };
            let text = String::from_utf8_lossy(line.content());
            lines.push(DiffLine {
                kind,
                old: line.old_lineno(),
                new: line.new_lineno(),
                text: text.trim_end_matches(['\n', '\r']).to_owned(),
                changes: Vec::new(),
                no_newline: false,
            });
        }
        mark_word_changes(&mut lines);
        out.hunks.push(Hunk {
            header: String::from_utf8_lossy(hunk.header()).trim_end().to_owned(),
            old_start: hunk.old_start(),
            old_lines: hunk.old_lines(),
            new_start: hunk.new_start(),
            new_lines: hunk.new_lines(),
            lines,
        });
    }
    out.lfs = lfs_change(&out.hunks);
    Ok(out)
}

/// Pair each run of deleted lines with the added lines right after it (first with first, and
/// so on) and mark what changed between the two lines of each pair.
fn mark_word_changes(lines: &mut [DiffLine]) {
    let mut i = 0;
    while i < lines.len() {
        if lines[i].kind != LineKind::Deleted {
            i += 1;
            continue;
        }
        let del_start = i;
        while i < lines.len() && lines[i].kind == LineKind::Deleted {
            i += 1;
        }
        let add_start = i;
        while i < lines.len() && lines[i].kind == LineKind::Added {
            i += 1;
        }
        let pairs = (add_start - del_start).min(i - add_start);
        for k in 0..pairs {
            let (old, new) = word_ranges(&lines[del_start + k].text, &lines[add_start + k].text);
            // A line rewritten almost entirely reads better without highlights.
            let old_len = utf16_len(&lines[del_start + k].text);
            let new_len = utf16_len(&lines[add_start + k].text);
            if mostly_changed(&old, old_len) && mostly_changed(&new, new_len) {
                continue;
            }
            lines[del_start + k].changes = old;
            lines[add_start + k].changes = new;
        }
    }
}

fn mostly_changed(ranges: &[(u32, u32)], len: u32) -> bool {
    let changed: u32 = ranges.iter().map(|(a, b)| b - a).sum();
    len > 0 && changed * 10 > len * 7
}

fn utf16_len(s: &str) -> u32 {
    s.encode_utf16().count() as u32
}

/// Split into words (letters, digits, `_`), runs of whitespace, and single other characters.
fn tokens(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let class = |c: char| {
        if c.is_alphanumeric() || c == '_' {
            0
        } else if c.is_whitespace() {
            1
        } else {
            2
        }
    };
    let mut prev: Option<(usize, u8)> = None;
    for (i, c) in s.char_indices() {
        let k = class(c);
        if let Some((_, pk)) = prev
            && (pk != k || k == 2)
        {
            out.push(&s[start..i]);
            start = i;
        }
        prev = Some((i, k));
    }
    if start < s.len() {
        out.push(&s[start..]);
    }
    out
}

/// Changed ranges of two versions of a line, as UTF-16 offsets: the tokens left after
/// removing the longest common token prefix and suffix, refined by an LCS over tokens when
/// the middle is short enough.
pub fn word_ranges(old: &str, new: &str) -> (Vec<Range>, Vec<Range>) {
    let a = tokens(old);
    let b = tokens(new);
    let mut pre = 0;
    while pre < a.len() && pre < b.len() && a[pre] == b[pre] {
        pre += 1;
    }
    let mut suf = 0;
    while suf < a.len() - pre && suf < b.len() - pre && a[a.len() - 1 - suf] == b[b.len() - 1 - suf]
    {
        suf += 1;
    }
    let (am, bm) = (&a[pre..a.len() - suf], &b[pre..b.len() - suf]);

    // Which middle tokens are unchanged (LCS), for lines that changed in several places.
    let (keep_a, keep_b) = if am.len() * bm.len() <= 40_000 {
        lcs_keep(am, bm)
    } else {
        (vec![false; am.len()], vec![false; bm.len()])
    };
    (ranges(&a, pre, &keep_a), ranges(&b, pre, &keep_b))
}

fn lcs_keep(a: &[&str], b: &[&str]) -> (Vec<bool>, Vec<bool>) {
    let (n, m) = (a.len(), b.len());
    let mut t = vec![0u16; (n + 1) * (m + 1)];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            t[i * (m + 1) + j] = if a[i] == b[j] {
                t[(i + 1) * (m + 1) + j + 1] + 1
            } else {
                t[(i + 1) * (m + 1) + j].max(t[i * (m + 1) + j + 1])
            };
        }
    }
    let (mut ka, mut kb) = (vec![false; n], vec![false; m]);
    let (mut i, mut j) = (0, 0);
    while i < n && j < m {
        if a[i] == b[j] {
            ka[i] = true;
            kb[j] = true;
            i += 1;
            j += 1;
        } else if t[(i + 1) * (m + 1) + j] >= t[i * (m + 1) + j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    (ka, kb)
}

/// UTF-16 ranges of the middle tokens (starting at `offset`) not marked as kept, merged.
fn ranges(tokens: &[&str], offset: usize, keep: &[bool]) -> Vec<(u32, u32)> {
    // Whitespace kept only between two changes would chop one highlight into pieces.
    let middle = &tokens[offset..offset + keep.len()];
    let keep: Vec<bool> = (0..keep.len())
        .map(|k| {
            keep[k]
                && !(middle[k].trim().is_empty()
                    && k > 0
                    && k + 1 < keep.len()
                    && !keep[k - 1]
                    && !keep[k + 1])
        })
        .collect();
    let mut pos: u32 = tokens[..offset].iter().map(|t| utf16_len(t)).sum();
    let mut out: Vec<(u32, u32)> = Vec::new();
    for (t, &k) in middle.iter().zip(&keep) {
        let len = utf16_len(t);
        if !k {
            match out.last_mut() {
                Some(last) if last.1 == pos => last.1 += len,
                _ => out.push((pos, pos + len)),
            }
        }
        pos += len;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_the_changed_word() {
        let (a, b) = word_ranges(
            "auto mirrorIter = mirroredBuffers.find(buffer);",
            "auto mirrorIter = mirroredBuffers.find(clangFileID);",
        );
        assert_eq!(a, vec![(39, 45)]);
        assert_eq!(b, vec![(39, 50)]);
    }

    #[test]
    fn marks_changes_in_two_places() {
        let (a, b) = word_ranges("let a = foo(1, x);", "let b = foo(1, y);");
        assert_eq!(a, vec![(4, 5), (15, 16)]);
        assert_eq!(b, vec![(4, 5), (15, 16)]);
    }

    #[test]
    fn insertion_marks_only_the_new_side() {
        let (a, b) = word_ranges("import Foo", "import Foo.Bar");
        assert!(a.is_empty());
        assert_eq!(b, vec![(10, 14)]);
    }

    #[test]
    fn offsets_are_utf16() {
        let (_, b) = word_ranges("é = 1", "é = 22");
        assert_eq!(b, vec![(4, 6)]);
        let (_, b) = word_ranges("😀 a", "😀 b");
        assert_eq!(b, vec![(3, 4)]);
    }

    #[test]
    fn recognises_images() {
        assert!(is_image("Assets/icon_512x512@2x.PNG"));
        assert!(!is_image("src/main.rs"));
    }
}

#[cfg(test)]
mod lfs_tests {
    use super::*;

    fn line(kind: LineKind, text: &str) -> DiffLine {
        DiffLine {
            kind,
            old: None,
            new: None,
            text: text.into(),
            changes: Vec::new(),
            no_newline: false,
        }
    }

    #[test]
    fn lfs_pointer_changes() {
        let hunk = |lines| Hunk {
            header: String::new(),
            old_start: 1,
            old_lines: 3,
            new_start: 1,
            new_lines: 3,
            lines,
        };
        let h = hunk(vec![
            line(
                LineKind::Context,
                "version https://git-lfs.github.com/spec/v1",
            ),
            line(LineKind::Deleted, "oid sha256:aaaa"),
            line(LineKind::Deleted, "size 10"),
            line(LineKind::Added, "oid sha256:bbbb"),
            line(LineKind::Added, "size 20"),
        ]);
        let c = lfs_change(&[h]).unwrap();
        assert_eq!(c.old.unwrap().size, 10);
        assert_eq!(c.new.unwrap().oid, "bbbb");
        let plain = hunk(vec![line(LineKind::Added, "hello")]);
        assert_eq!(lfs_change(&[plain]), None);
    }
}
