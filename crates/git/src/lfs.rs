//! Git LFS: whether it's installed and used, the tracked patterns, pull, track and untrack
//! (all through `git lfs`), and recognizing pointer files so diffs can describe them.

use std::path::Path;

use serde::Serialize;

use crate::Result;
use crate::cli::Git;
use crate::ops::{Progress, arg};

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LfsInfo {
    /// `git lfs version`, when Git LFS is installed.
    pub version: Option<String>,
    /// Patterns tracked by .gitattributes files (`*.psd`).
    pub patterns: Vec<String>,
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
            (!pattern.is_empty()).then(|| pattern.to_owned())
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
    }
}
