//! Looking into history: blame and a file's history. These read git's own output
//! (`blame --porcelain`, `log --follow`), which is faster than libgit2 for them and follows
//! renames the way git users expect.

use std::collections::HashMap;
use std::path::Path;

use serde::Serialize;

use crate::cli::Git;
use crate::{Error, FileStatus, Result};

/// The commit a blamed line comes from.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BlameCommit {
    /// All zeros for lines not committed yet.
    pub oid: String,
    pub author_name: String,
    pub author_email: String,
    pub time: i64,
    pub summary: String,
    /// The file's path in that commit (it may have been renamed since).
    pub path: String,
    /// The commit's parent and the file's path there, to blame the file as it was before
    /// this commit; `None` when the commit added the file.
    pub previous: Option<BlamePrevious>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BlamePrevious {
    pub oid: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BlameLine {
    /// Index into `Blame::commits`.
    pub commit: usize,
    /// The line's number in that commit's version of the file (1-based).
    pub original_line: u32,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Blame {
    pub commits: Vec<BlameCommit>,
    pub lines: Vec<BlameLine>,
}

/// Parse `git blame --porcelain`.
pub fn parse_blame(out: &str) -> Result<Blame> {
    let mut blame = Blame::default();
    let mut index: HashMap<String, usize> = HashMap::new();
    let mut lines = out.lines();
    let bad = || Error::Cli("unexpected output from git blame".into());
    while let Some(header) = lines.next() {
        if header.is_empty() {
            continue;
        }
        let mut parts = header.split(' ');
        let oid = parts.next().ok_or_else(bad)?.to_owned();
        let original_line = parts.next().and_then(|n| n.parse().ok()).ok_or_else(bad)?;
        let commit = match index.get(&oid) {
            Some(&i) => i,
            None => {
                blame.commits.push(BlameCommit {
                    oid: oid.clone(),
                    author_name: String::new(),
                    author_email: String::new(),
                    time: 0,
                    summary: String::new(),
                    path: String::new(),
                    previous: None,
                });
                index.insert(oid, blame.commits.len() - 1);
                blame.commits.len() - 1
            }
        };
        // Details (only the first time a commit appears), then the line itself after a tab.
        loop {
            let l = lines.next().ok_or_else(bad)?;
            if let Some(text) = l.strip_prefix('\t') {
                blame.lines.push(BlameLine {
                    commit,
                    original_line,
                    text: text.strip_suffix('\r').unwrap_or(text).to_owned(),
                });
                break;
            }
            let (key, value) = l.split_once(' ').unwrap_or((l, ""));
            let c = &mut blame.commits[commit];
            match key {
                "author" => c.author_name = value.to_owned(),
                "author-mail" => {
                    c.author_email = value
                        .trim_start_matches('<')
                        .trim_end_matches('>')
                        .to_owned()
                }
                "author-time" => c.time = value.parse().unwrap_or(0),
                "summary" => c.summary = value.to_owned(),
                "filename" => c.path = unquote(value),
                "previous" => {
                    if let Some((oid, path)) = value.split_once(' ') {
                        c.previous = Some(BlamePrevious {
                            oid: oid.to_owned(),
                            path: unquote(path),
                        });
                    }
                }
                _ => {}
            }
        }
    }
    Ok(blame)
}

/// One commit that changed a file.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FileRevision {
    pub oid: String,
    pub author_name: String,
    pub author_email: String,
    pub time: i64,
    pub summary: String,
    /// The file's path in this commit.
    pub path: String,
    /// Its path before, when this commit renamed or copied it.
    pub old_path: Option<String>,
    pub status: FileStatus,
}

/// A path as git prints it: as is, or C-quoted (`"r\\303\\251sum\\303\\251.txt"`) when it
/// has non-ASCII or special characters.
pub(crate) fn unquote(s: &str) -> String {
    let Some(inner) = s.strip_prefix('"').and_then(|t| t.strip_suffix('"')) else {
        return s.to_owned();
    };
    let mut bytes = Vec::with_capacity(inner.len());
    let mut it = inner.bytes().peekable();
    while let Some(b) = it.next() {
        if b != b'\\' {
            bytes.push(b);
            continue;
        }
        match it.next() {
            Some(d @ b'0'..=b'7') => {
                let mut v = u32::from(d - b'0');
                for _ in 0..2 {
                    if let Some(&n @ b'0'..=b'7') = it.peek() {
                        v = v * 8 + u32::from(n - b'0');
                        it.next();
                    }
                }
                bytes.push(v as u8);
            }
            Some(b'n') => bytes.push(b'\n'),
            Some(b't') => bytes.push(b'\t'),
            Some(b'r') => bytes.push(b'\r'),
            Some(b'a') => bytes.push(7),
            Some(b'b') => bytes.push(8),
            Some(b'f') => bytes.push(12),
            Some(b'v') => bytes.push(11),
            Some(other) => bytes.push(other),
            None => bytes.push(b'\\'),
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

const RECORD: char = '\u{1e}';
const FIELD: char = '\u{1f}';

/// Parse `git log --format=%x1e%H%x1f%an%x1f%ae%x1f%at%x1f%s --name-status`.
pub fn parse_file_log(out: &str) -> Vec<FileRevision> {
    let mut revs = Vec::new();
    for record in out.split(RECORD).filter(|r| !r.trim().is_empty()) {
        let mut lines = record.lines();
        let header: Vec<&str> = lines.next().unwrap_or_default().split(FIELD).collect();
        let [oid, name, email, time, summary] = header[..] else {
            continue;
        };
        // Merges list no files unless asked; one line per file otherwise.
        let Some(change) = lines.map(str::trim_end).find(|l| !l.is_empty()) else {
            continue;
        };
        let cols: Vec<String> = change.split('\t').map(unquote).collect();
        let cols: Vec<&str> = cols.iter().map(String::as_str).collect();
        let (status, path, old_path) = match (cols[0].chars().next(), cols.len()) {
            (Some('R'), 3) => (FileStatus::Renamed, cols[2], Some(cols[1])),
            (Some('C'), 3) => (FileStatus::Copied, cols[2], Some(cols[1])),
            (Some('A'), 2) => (FileStatus::Added, cols[1], None),
            (Some('D'), 2) => (FileStatus::Deleted, cols[1], None),
            (Some('T'), 2) => (FileStatus::TypeChanged, cols[1], None),
            (Some(_), 2) => (FileStatus::Modified, cols[1], None),
            _ => continue,
        };
        revs.push(FileRevision {
            oid: oid.to_owned(),
            author_name: name.to_owned(),
            author_email: email.to_owned(),
            time: time.parse().unwrap_or(0),
            summary: summary.to_owned(),
            path: path.to_owned(),
            old_path: old_path.map(str::to_owned),
            status,
        });
    }
    revs
}

impl Git {
    /// Blame `path` at `rev`, or the working copy when `rev` is `None`.
    pub fn blame(&self, dir: &Path, rev: Option<&str>, path: &str) -> Result<Blame> {
        let mut args = vec!["blame", "--porcelain"];
        if let Some(r) = rev {
            args.push(crate::ops::arg(r, "revision")?);
        }
        args.push("--");
        args.push(path);
        parse_blame(&self.run(dir, &args, None)?)
    }

    /// The commits that changed `path`, newest first, following renames, from `rev` (HEAD
    /// when `None`).
    pub fn file_history(
        &self,
        dir: &Path,
        rev: Option<&str>,
        path: &str,
    ) -> Result<Vec<FileRevision>> {
        let mut args = vec![
            "log",
            "--follow",
            "-M",
            "--name-status",
            "--format=%x1e%H%x1f%an%x1f%ae%x1f%at%x1f%s",
        ];
        if let Some(r) = rev {
            args.push(crate::ops::arg(r, "revision")?);
        }
        args.push("--");
        args.push(path);
        Ok(parse_file_log(&self.run(dir, &args, None)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unquotes_paths() {
        assert_eq!(unquote("plain.txt"), "plain.txt");
        assert_eq!(unquote("\"r\\303\\251sum\\303\\251.txt\""), "résumé.txt");
        assert_eq!(unquote("\"a\\tb \\\"q\\\" \\\\.txt\""), "a\tb \"q\" \\.txt");
        let log = "\u{1e}abc\u{1f}Ann\u{1f}a@x\u{1f}20\u{1f}Rename\n\nR087\t\"old \\303\\251.rs\"\t\"n\\303\\251w.rs\"\n";
        let revs = parse_file_log(log);
        assert_eq!(
            (revs[0].path.as_str(), revs[0].old_path.as_deref()),
            ("néw.rs", Some("old é.rs"))
        );
    }

    #[test]
    fn parses_blame_porcelain() {
        let out = "\
1111111111111111111111111111111111111111 1 1 2
author Ann
author-mail <ann@example.com>
author-time 1700000000
author-tz +0000
summary First
filename src/a.txt
\tone\r
1111111111111111111111111111111111111111 2 2
\ttwo
0000000000000000000000000000000000000000 3 3 1
author Not Committed Yet
author-mail <not.committed.yet>
author-time 1700000100
summary Version of src/a.txt from src/a.txt
previous 1111111111111111111111111111111111111111 src/a.txt
filename src/a.txt
\tthree
";
        let b = parse_blame(out).unwrap();
        assert_eq!(b.commits.len(), 2);
        assert_eq!(b.commits[0].author_email, "ann@example.com");
        assert_eq!(b.commits[0].summary, "First");
        assert_eq!(b.lines.len(), 3);
        assert_eq!(b.lines[0].text, "one");
        assert_eq!(b.lines[1].commit, 0);
        assert_eq!(b.lines[2].commit, 1);
        assert_eq!(b.lines[2].original_line, 3);
        assert_eq!(b.commits[0].previous, None);
        assert_eq!(
            b.commits[1].previous,
            Some(BlamePrevious {
                oid: "1".repeat(40),
                path: "src/a.txt".into()
            })
        );
    }

    #[test]
    fn parses_file_log() {
        let out = "\u{1e}aaa\u{1f}Ann\u{1f}a@x\u{1f}20\u{1f}Rename\n\nR087\told.rs\tnew.rs\n\
                   \u{1e}mmm\u{1f}Bob\u{1f}b@x\u{1f}15\u{1f}Merge\n\n\
                   \u{1e}bbb\u{1f}Bob\u{1f}b@x\u{1f}10\u{1f}Add\n\nA\told.rs\n";
        let r = parse_file_log(out);
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].status, FileStatus::Renamed);
        assert_eq!(
            (r[0].path.as_str(), r[0].old_path.as_deref()),
            ("new.rs", Some("old.rs"))
        );
        assert_eq!((r[1].oid.as_str(), r[1].status), ("bbb", FileStatus::Added));
        assert_eq!(r[1].time, 10);
    }
}
