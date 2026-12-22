//! Git LFS: whether it's installed and used, the tracked patterns, pull, track and untrack,
//! file locks on the server (all through `git lfs`), and recognizing pointer files so diffs
//! can describe them.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::cli::Git;
use crate::ops::{Progress, arg};
use crate::{Error, Result};

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LfsInfo {
    /// `git lfs version`, when Git LFS is installed.
    pub version: Option<String>,
    /// Patterns tracked by .gitattributes files (`*.psd`).
    pub patterns: Vec<String>,
}

/// A file locked on the LFS server, so others don't change it at the same time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LfsLock {
    pub id: String,
    pub path: String,
    pub owner: String,
    /// Seconds since the epoch; 0 when unknown.
    pub locked_at: i64,
    /// Locked by the signed-in user. `None` when the server can't tell.
    pub mine: Option<bool>,
}

#[derive(Deserialize)]
struct RawOwner {
    #[serde(default)]
    name: String,
}

#[derive(Deserialize)]
struct RawLock {
    id: String,
    path: String,
    owner: Option<RawOwner>,
    #[serde(default)]
    locked_at: String,
}

#[derive(Deserialize)]
struct RawVerified {
    #[serde(default)]
    ours: Vec<RawLock>,
    #[serde(default)]
    theirs: Vec<RawLock>,
}

impl RawLock {
    fn lock(self, mine: Option<bool>) -> LfsLock {
        LfsLock {
            id: self.id,
            path: self.path,
            owner: self.owner.map(|o| o.name).unwrap_or_default(),
            locked_at: rfc3339(&self.locked_at),
            mine,
        }
    }
}

/// `2024-01-02T03:04:05Z` (fractions and offsets allowed) → seconds since the epoch, else 0.
fn rfc3339(s: &str) -> i64 {
    let n = |r: std::ops::Range<usize>| s.get(r).and_then(|t| t.parse::<i64>().ok());
    let (Some(y), Some(m), Some(d), Some(hh), Some(mm), Some(ss)) =
        (n(0..4), n(5..7), n(8..10), n(11..13), n(14..16), n(17..19))
    else {
        return 0;
    };
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    let days = era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468;
    let mut t = days * 86_400 + hh * 3600 + mm * 60 + ss;
    let rest = &s[19.min(s.len())..];
    if let Some(i) = rest.find(['+', '-']) {
        let o = &rest[i..];
        if let (Some(oh), Some(om)) = (
            o.get(1..3).and_then(|x| x.parse::<i64>().ok()),
            o.get(4..6).and_then(|x| x.parse::<i64>().ok()),
        ) {
            let off = oh * 3600 + om * 60;
            t += if o.starts_with('+') { -off } else { off };
        }
    }
    t
}

/// `git lfs locks --verify --json` (ours and theirs) or `git lfs locks --json` (a list).
pub(crate) fn parse_locks(json: &str) -> Result<Vec<LfsLock>> {
    let bad =
        |e: serde_json::Error| Error::Cli(format!("Unexpected answer from git lfs locks: {e}"));
    let json = json.trim();
    let mut out: Vec<LfsLock> = if json.starts_with('{') {
        let v: RawVerified = serde_json::from_str(json).map_err(bad)?;
        v.ours
            .into_iter()
            .map(|l| l.lock(Some(true)))
            .chain(v.theirs.into_iter().map(|l| l.lock(Some(false))))
            .collect()
    } else if json.is_empty() {
        Vec::new()
    } else {
        let v: Vec<RawLock> = serde_json::from_str(json).map_err(bad)?;
        v.into_iter().map(|l| l.lock(None)).collect()
    };
    out.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(out)
}

/// An LFS pointer file: what is stored in git instead of the large file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LfsPointer {
    pub oid: String,
    pub size: u64,
}

const POINTER_VERSION: &str = "version https://git-lfs.github.com/spec/v1";

/// The pointer in `text`, if it is one (small, starts with the spec line, has oid and size).
pub fn lfs_pointer(text: &[u8]) -> Option<LfsPointer> {
    if text.len() > 1024 {
        return None;
    }
    let text = std::str::from_utf8(text).ok()?;
    let mut lines = text.lines();
    if lines.next()?.trim_end() != POINTER_VERSION {
        return None;
    }
    let (mut oid, mut size) = (None, None);
    for line in lines {
        if let Some(v) = line.strip_prefix("oid sha256:") {
            oid = Some(v.trim().to_owned());
        } else if let Some(v) = line.strip_prefix("size ") {
            size = v.trim().parse().ok();
        }
    }
    Some(LfsPointer {
        oid: oid?,
        size: size?,
    })
}

/// The patterns in `git lfs track`'s listing: `    *.psd (.gitattributes)`.
/// Patterns under "Listing excluded patterns" are left out.
pub fn parse_track_list(output: &str) -> Vec<String> {
    let mut excluded = false;
    // The same pattern can be in several .gitattributes files: list it once.
    let mut seen = std::collections::HashSet::new();
    output
        .lines()
        .filter(|l| {
            if l.starts_with("Listing") {
                excluded = l.contains("excluded");
            }
            !excluded && (l.starts_with(' ') || l.starts_with('\t'))
        })
        .filter_map(|l| {
            let l = l.trim();
            let pattern = match l.rfind(" (") {
                Some(i) if l.ends_with(')') => &l[..i],
                _ => l,
            };
            (!pattern.is_empty() && seen.insert(pattern.to_owned())).then(|| pattern.to_owned())
        })
        .collect()
}

impl Git {
    /// Installed Git LFS and the patterns this repository tracks.
    pub fn lfs_info(&self, dir: &Path) -> LfsInfo {
        let version = self
            .run(dir, &["lfs", "version"], None)
            .ok()
            .map(|v| v.trim().to_owned())
            .filter(|v| !v.is_empty());
        let patterns = if version.is_some() {
            self.run(dir, &["lfs", "track"], None)
                .map(|o| parse_track_list(&o))
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        LfsInfo { version, patterns }
    }

    /// Set up Git LFS's hooks in this repository (`git lfs install --local`).
    pub fn lfs_install(&self, dir: &Path) -> Result<()> {
        self.run(dir, &["lfs", "install", "--local"], None)
            .map(drop)
    }

    /// Download the large files of the current checkout and put them in place.
    pub fn lfs_pull(&self, dir: &Path, p: Progress) -> Result<()> {
        self.run_progress(Some(dir), &["lfs", "pull"], p.line, p.started)
            .map(drop)
    }

    /// Track `pattern` with LFS (writes .gitattributes; stage it to commit).
    pub fn lfs_track(&self, dir: &Path, pattern: &str) -> Result<()> {
        self.run(
            dir,
            &["lfs", "track", "--", arg(pattern.trim(), "pattern")?],
            None,
        )?;
        self.run(dir, &["add", "--", ".gitattributes"], None)
            .map(drop)
    }

    /// The locks on the server for this repository's LFS remote. Which ones are the user's
    /// is asked for (`--verify`) and left unknown if the server can't say.
    pub fn lfs_locks(&self, dir: &Path) -> Result<Vec<LfsLock>> {
        match self.run(dir, &["lfs", "locks", "--verify", "--json"], None) {
            Ok(out) => parse_locks(&out),
            Err(_) => parse_locks(&self.run(dir, &["lfs", "locks", "--json"], None)?),
        }
    }

    /// Lock a file (a path relative to the repository) on the LFS server.
    pub fn lfs_lock(&self, dir: &Path, path: &str) -> Result<()> {
        self.run(dir, &["lfs", "lock", "--", arg(path, "path")?], None)
            .map(drop)
    }

    /// Unlock a file. `force` breaks someone else's lock (the server must allow it).
    pub fn lfs_unlock(&self, dir: &Path, path: &str, force: bool) -> Result<()> {
        let mut args = vec!["lfs", "unlock"];
        if force {
            args.push("--force");
        }
        args.extend(["--", arg(path, "path")?]);
        self.run(dir, &args, None).map(drop)
    }

    pub fn lfs_untrack(&self, dir: &Path, pattern: &str) -> Result<()> {
        self.run(
            dir,
            &["lfs", "untrack", "--", arg(pattern, "pattern")?],
            None,
        )?;
        self.run(dir, &["add", "--", ".gitattributes"], None)
            .map(drop)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locks() {
        let verified = r#"{"ours":[{"id":"2","path":"b.psd","owner":{"name":"me"},"locked_at":"2024-01-02T03:04:05.123Z"}],
                          "theirs":[{"id":"1","path":"a.psd","owner":{"name":"ann"},"locked_at":"2024-01-02T05:04:05+02:00"}]}"#;
        let l = parse_locks(verified).unwrap();
        assert_eq!(
            l.iter()
                .map(|x| (x.path.as_str(), x.mine))
                .collect::<Vec<_>>(),
            [("a.psd", Some(false)), ("b.psd", Some(true))]
        );
        assert_eq!(
            (l[0].owner.as_str(), l[0].locked_at),
            ("ann", 1_704_164_645)
        );
        assert_eq!(l[1].locked_at, 1_704_164_645);
        let plain = parse_locks(r#"[{"id":"1","path":"a.psd","locked_at":""}]"#).unwrap();
        assert_eq!(
            (plain[0].mine, plain[0].owner.as_str(), plain[0].locked_at),
            (None, "", 0)
        );
        assert!(parse_locks("").unwrap().is_empty());
        assert!(parse_locks("{nope").is_err());
    }

    #[test]
    fn pointers() {
        let p = b"version https://git-lfs.github.com/spec/v1\noid sha256:4d7a214614ab2935c943f9e0ff69d22eadbb8f32b1258daaa5e2ca24d17e2393\nsize 12345\n";
        assert_eq!(
            lfs_pointer(p),
            Some(LfsPointer {
                oid: "4d7a214614ab2935c943f9e0ff69d22eadbb8f32b1258daaa5e2ca24d17e2393".into(),
                size: 12345
            })
        );
        assert_eq!(lfs_pointer(b"hello\n"), None);
        assert_eq!(
            lfs_pointer(b"version https://git-lfs.github.com/spec/v1\nsize 1\n"),
            None
        );
    }

    #[test]
    fn track_list() {
        let out = "Listing tracked patterns\n    *.psd (.gitattributes)\n    assets/*.bin (assets/.gitattributes)\nListing excluded patterns\n    *.txt (.gitattributes)\n";
        assert_eq!(parse_track_list(out), vec!["*.psd", "assets/*.bin"]);
        assert!(parse_track_list("Listing tracked patterns\n").is_empty());
        let twice = "Listing tracked patterns\n    *.psd (.gitattributes)\n    *.psd (art/.gitattributes)\n";
        assert_eq!(parse_track_list(twice), vec!["*.psd"]);
    }
}
