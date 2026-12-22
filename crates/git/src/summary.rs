//! What the Repository Manager shows about a repository without opening it in a tab: its
//! summary (branch, changes, size, commits, remotes, README) and statistics (commits per
//! month, files by type); and finding repositories in a folder.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::cli::Git;
use crate::{Repository, Result};

/// HEAD's commit count, and the times of its first (oldest root) and last commit.
fn commit_stats(git: &Git, dir: &Path) -> Option<(usize, Option<i64>, Option<i64>)> {
    let count = git
        .run(dir, &["rev-list", "--count", "HEAD", "--"], None)
        .ok()?
        .trim()
        .parse()
        .ok()?;
    let times = |args: &[&str]| -> Option<Vec<i64>> {
        let out = git.run(dir, args, None).ok()?;
        Some(out.lines().filter_map(|l| l.trim().parse().ok()).collect())
    };
    let last = times(&["log", "-1", "--format=%ct", "HEAD", "--"])?
        .into_iter()
        .max();
    let first = times(&["log", "--max-parents=0", "--format=%ct", "HEAD", "--"])?
        .into_iter()
        .min();
    Some((count, first, last))
}

/// Most months the statistics go back.
pub const MONTHS: usize = 12;
/// Most file types listed; the rest are summed as "Other".
const MAX_TYPES: usize = 8;
/// Folders not searched for repositories.
const SKIP_DIRS: &[&str] = &[
    "node_modules",
    "target",
    "vendor",
    "build",
    "dist",
    ".build",
];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub path: PathBuf,
    pub name: String,
    pub branch: Option<String>,
    pub detached: bool,
    pub changed_files: usize,
    /// Bytes in the `.git` folder.
    pub size: u64,
    /// Commits reachable from HEAD.
    pub commits: usize,
    pub first_commit: Option<i64>,
    pub last_commit: Option<i64>,
    pub remotes: Vec<(String, String)>,
    /// The README at HEAD: its path and text (UTF-8, at most 512 KiB).
    pub readme: Option<(String, String)>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FileType {
    /// Lowercase extension without the dot; `""` for files without one, `"other"` for the rest.
    pub ext: String,
    pub files: usize,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Statistics {
    /// Commits per month from HEAD, oldest first, ending with the current month; labels are
    /// `YYYY-MM`.
    pub months: Vec<(String, usize)>,
    pub types: Vec<FileType>,
    pub files: usize,
}

const README_NAMES: &[&str] = &[
    "readme.md",
    "readme.markdown",
    "readme",
    "readme.txt",
    "readme.rst",
];

impl Repository {
    /// `git` counts the commits when it can: it reads git's commit-graph file, so a big
    /// history takes milliseconds instead of reading every commit.
    pub fn summary(&self, git: &Git) -> Result<Summary> {
        let info = self.info()?;
        let mut commits = 0;
        let (mut first, mut last) = (None, None);
        let counted = if info.head.unborn {
            None
        } else {
            commit_stats(git, &info.path)
        };
        if let Some((n, f, l)) = counted {
            (commits, first, last) = (n, f, l);
        } else if !info.head.unborn {
            let mut walk = self.repo.revwalk()?;
            walk.push_head()?;
            for oid in walk {
                let oid = oid?;
                commits += 1;
                let t = self.repo.find_commit(oid)?.time().seconds();
                first = Some(first.map_or(t, |f: i64| f.min(t)));
                last = Some(last.map_or(t, |l: i64| l.max(t)));
            }
        }
        let changed_files = if info.bare {
            0
        } else {
            let s = self.status()?;
            let mut paths: std::collections::HashSet<&str> = Default::default();
            paths.extend(s.unstaged.iter().map(|f| f.path.as_str()));
            paths.extend(s.staged.iter().map(|f| f.path.as_str()));
            paths.len()
        };
        Ok(Summary {
            size: dir_size(&info.git_dir),
            branch: info.head.branch.clone(),
            detached: info.head.detached,
            name: info.name.clone(),
            path: info.path.clone(),
            changed_files,
            commits,
            first_commit: first,
            last_commit: last,
            remotes: self.remote_urls()?,
            readme: if info.head.unborn {
                None
            } else {
                self.readme()
            },
        })
    }

    fn readme(&self) -> Option<(String, String)> {
        let tree = self.repo.head().ok()?.peel_to_tree().ok()?;
        let entry = README_NAMES.iter().find_map(|want| {
            tree.iter().find(|e| {
                e.name().is_ok_and(|n| n.eq_ignore_ascii_case(want))
                    && e.kind() == Some(git2::ObjectType::Blob)
            })
        })?;
        let blob = self.repo.find_blob(entry.id()).ok()?;
        if blob.size() > 512 * 1024 {
            return None;
        }
        let text = std::str::from_utf8(blob.content()).ok()?.to_owned();
        Some((entry.name().ok()?.to_owned(), text))
    }

    /// Commits per month (the last [`MONTHS`], counted in UTC) and files by type at HEAD.
    pub fn statistics(&self, now: i64) -> Result<Statistics> {
        let months = month_labels(now, MONTHS);
        let mut counts: HashMap<&str, usize> = HashMap::new();
        let mut types: HashMap<String, (usize, u64)> = HashMap::new();
        let mut files = 0;
        if self.repo.head().is_ok_and(|h| h.target().is_some()) {
            let oldest = months.first().cloned().unwrap_or_default();
            let mut walk = self.repo.revwalk()?;
            walk.push_head()?;
            walk.set_sorting(git2::Sort::TIME)?;
            for oid in walk {
                let commit = self.repo.find_commit(oid?)?;
                let label = month_of(commit.time().seconds());
                if label < oldest {
                    // Sorted by time: everything after is older (dates can be out of order
                    // after rebases, so this is close enough for a chart).
                    break;
                }
                if let Some(m) = months.iter().find(|m| **m == label) {
                    *counts.entry(m.as_str()).or_default() += 1;
                }
            }
            let tree = self.repo.head()?.peel_to_tree()?;
            let odb = self.repo.odb()?;
            tree.walk(git2::TreeWalkMode::PreOrder, |_, entry| {
                if entry.kind() == Some(git2::ObjectType::Blob) {
                    let name = entry.name().unwrap_or_default();
                    let bytes = odb
                        .read_header(entry.id())
                        .map(|(n, _)| n as u64)
                        .unwrap_or(0);
                    let t = types.entry(extension(name)).or_default();
                    t.0 += 1;
                    t.1 += bytes;
                    files += 1;
                }
                git2::TreeWalkResult::Ok
            })?;
        }
        let mut list: Vec<FileType> = types
            .into_iter()
            .map(|(ext, (files, bytes))| FileType { ext, files, bytes })
            .collect();
        list.sort_by(|a, b| b.bytes.cmp(&a.bytes).then(a.ext.cmp(&b.ext)));
        if list.len() > MAX_TYPES {
            let rest = list.split_off(MAX_TYPES - 1);
            list.push(FileType {
                ext: "other".into(),
                files: rest.iter().map(|t| t.files).sum(),
                bytes: rest.iter().map(|t| t.bytes).sum(),
            });
        }
        Ok(Statistics {
            months: months
                .iter()
                .map(|m| (m.clone(), counts.get(m.as_str()).copied().unwrap_or(0)))
                .collect(),
            types: list,
            files,
        })
    }
}

fn extension(name: &str) -> String {
    match name.rsplit_once('.') {
        // `.gitignore` has no extension; it is a dotfile.
        Some((stem, ext)) if !stem.is_empty() => ext.to_lowercase(),
        _ => String::new(),
    }
}

/// `YYYY-MM` (UTC) of a time.
fn month_of(seconds: i64) -> String {
    let (y, m) = civil(seconds.div_euclid(86_400));
    format!("{y:04}-{m:02}")
}

/// The last `n` months up to the one containing `now`, oldest first.
fn month_labels(now: i64, n: usize) -> Vec<String> {
    let (mut y, mut m) = civil(now.div_euclid(86_400));
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        out.push(format!("{y:04}-{m:02}"));
        if m == 1 {
            y -= 1;
            m = 12;
        } else {
            m -= 1;
        }
    }
    out.reverse();
    out
}

/// Year and month of a day count since 1970-01-01 (Howard Hinnant's civil_from_days).
fn civil(days: i64) -> (i64, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m)
}

fn dir_size(dir: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => dir_size(&e.path()),
            Ok(t) if t.is_file() => e.metadata().map(|m| m.len()).unwrap_or(0),
            _ => 0,
        })
        .sum()
}

/// Git repositories (working copies, and bare repositories named `*.git`) under `dir`, at
/// most `depth` folders down. Repositories are not searched inside, nor are hidden folders
/// and the usual build and dependency folders. Sorted.
pub fn find_repositories(dir: &Path, depth: usize) -> Vec<PathBuf> {
    let mut out = Vec::new();
    find(dir, depth, &mut out);
    out.sort();
    out
}

fn find(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if dir.join(".git").exists()
        || (dir.extension().is_some_and(|e| e == "git") && dir.join("HEAD").is_file())
    {
        out.push(dir.to_path_buf());
        return;
    }
    if depth == 0 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let name = e.file_name();
        let name = name.to_string_lossy();
        // Not symlinks: they can loop.
        if !e.file_type().is_ok_and(|t| t.is_dir())
            || name.starts_with('.')
            || SKIP_DIRS.contains(&name.as_ref())
        {
            continue;
        }
        find(&e.path(), depth - 1, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn months_and_extensions() {
        assert_eq!(month_of(0), "1970-01");
        assert_eq!(month_of(1_704_164_645), "2024-01");
        assert_eq!(month_of(951_825_600), "2000-02");
        // 2024-03-15
        assert_eq!(
            month_labels(1_710_460_800, 4),
            ["2023-12", "2024-01", "2024-02", "2024-03"]
        );
        assert_eq!(extension("main.RS"), "rs");
        assert_eq!(extension(".gitignore"), "");
        assert_eq!(extension("Makefile"), "");
        assert_eq!(extension("a.tar.gz"), "gz");
    }
}
