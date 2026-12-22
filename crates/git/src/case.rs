//! Case-insensitive disks (macOS and Windows by default): what git doesn't sort out by itself.
//!
//! - A folder opened as `~/code/app` and as `~/Code/App` is one repository: [`disk_case`]
//!   gives the names as they are on disk, so it is recognized and listed once.
//! - Files whose paths differ only in case (`README.md` and `readme.md`, committed on Linux)
//!   can't both exist: one overwrites the other and always shows as changed.
//! - A file renamed on disk only in case (`readme.md` → `README.md` in Finder) isn't seen
//!   by git as a change (`core.ignorecase`), so the old name stays in the repository.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::ffi::{OsStr, OsString};
use std::path::{Component, Path, PathBuf};

use serde::Serialize;

use crate::cli::Git;
use crate::ops::arg;
use crate::{Error, Repository, Result};

/// `path` with each existing component spelled as it is on disk (the rest as given).
/// Symbolic links are kept, unlike `canonicalize`.
pub fn disk_case(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    let mut found = true;
    for c in path.components() {
        match c {
            Component::Normal(name) if found => {
                let real = std::fs::read_dir(if out.as_os_str().is_empty() {
                    Path::new(".")
                } else {
                    &out
                })
                .ok()
                .and_then(|entries| {
                    spelled_on_disk(name, entries.flatten().map(|e| e.file_name()))
                });
                match real {
                    Some(real) => out.push(real),
                    None => {
                        // Not in the listing but there all the same (a Windows short name
                        // like RUNNER~1, or a folder that can't be listed): kept as written,
                        // and the parts after it are still looked up. Missing: the rest is
                        // kept as written.
                        out.push(name);
                        found = out.exists();
                    }
                }
            }
            c => out.push(c.as_os_str()),
        }
    }
    out
}

/// The entry among `names` that is `name` up to case: itself if present, else the only
/// one that differs in case.
fn spelled_on_disk(
    name: &std::ffi::OsStr,
    names: impl Iterator<Item = OsString>,
) -> Option<OsString> {
    let want = name.to_string_lossy().to_lowercase();
    let mut matches = Vec::new();
    for n in names {
        if n == name {
            return Some(n);
        }
        if n.to_string_lossy().to_lowercase() == want {
            matches.push(n);
        }
    }
    (matches.len() == 1).then(|| matches.remove(0))
}

/// What a case-insensitive disk does to this repository's files.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CaseProblems {
    /// Groups of committed paths that differ only in case: only one of each can be on disk.
    pub clashes: Vec<Vec<String>>,
    /// Files renamed only in case on disk that git still knows by the old name.
    pub renamed: Vec<CaseRename>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CaseRename {
    /// The name in the repository.
    pub path: String,
    /// The name on disk.
    pub disk: String,
}

impl Repository {
    /// The disk ignores case for this repository (`core.ignorecase`, which git sets when
    /// it creates or clones one).
    pub fn ignores_case(&self) -> bool {
        self.repo
            .config()
            .and_then(|c| c.get_bool("core.ignorecase"))
            .unwrap_or(false)
    }

    /// Case problems among the files in the index; none where the disk tells case apart.
    pub fn case_problems(&self) -> Result<CaseProblems> {
        if !self.ignores_case() || self.repo.is_bare() {
            return Ok(CaseProblems::default());
        }
        let paths: Vec<String> = self
            .repo
            .index()?
            .iter()
            .filter(|e| (e.flags >> 12) & 3 == 0) // stage 0: not a conflict side
            .map(|e| String::from_utf8_lossy(&e.path).into_owned())
            .collect();
        Ok(problems(&self.workdir(), &paths))
    }
}

impl Git {
    /// Record a rename made on disk only in case: the index entry `path` becomes `disk`,
    /// with the same content (changes in the file stay unstaged). `git mv` can't do it once
    /// the file has its new name.
    pub fn case_rename(&self, dir: &Path, path: &str, disk: &str) -> Result<()> {
        let entry = self.run(
            dir,
            &[
                "--literal-pathspecs",
                "ls-files",
                "-s",
                "--",
                arg(path, "path")?,
            ],
            None,
        )?;
        let (info, _) = entry
            .lines()
            .next()
            .and_then(|l| l.split_once('\t'))
            .ok_or_else(|| Error::Cli(format!("{path} isn't in the repository.")))?;
        let mut parts = info.split_whitespace();
        let (Some(mode), Some(oid)) = (parts.next(), parts.next()) else {
            return Err(Error::Cli(format!(
                "Unexpected answer from git ls-files: {entry}"
            )));
        };
        if disk.contains(['\n', '\t']) || disk.to_lowercase() != path.to_lowercase() {
            return Err(Error::Cli(format!("{disk} isn't {path} in another case.")));
        }
        let lines = format!("0 {oid}\t{path}\n{mode} {oid}\t{disk}\n");
        self.run(dir, &["update-index", "--index-info"], Some(&lines))
            .map(drop)
    }
}

/// A folder's file names, in order and as a set.
type Listing = (Vec<OsString>, HashSet<OsString>);

fn problems(root: &Path, paths: &[String]) -> CaseProblems {
    let mut groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for p in paths {
        groups.entry(p.to_lowercase()).or_default().push(p.clone());
    }
    let clashes: Vec<Vec<String>> = groups.into_values().filter(|g| g.len() > 1).collect();
    let clashing: HashSet<&String> = clashes.iter().flatten().collect();

    // Each folder is read once, for the names of the files in it (and a set of them, to
    // find a name spelled the same in constant time).
    let mut listings: HashMap<String, Option<Listing>> = HashMap::new();
    let mut renamed = Vec::new();
    for p in paths {
        if clashing.contains(p) {
            continue;
        }
        let (dir, name) = p.rsplit_once('/').unwrap_or(("", p));
        let listing = listings.entry(dir.to_owned()).or_insert_with(|| {
            std::fs::read_dir(root.join(dir)).ok().map(|r| {
                let names: Vec<OsString> = r.flatten().map(|e| e.file_name()).collect();
                let set = names.iter().cloned().collect();
                (names, set)
            })
        });
        let Some((names, set)) = listing else {
            continue;
        };
        if set.contains(OsStr::new(name)) {
            continue;
        }
        if let Some(real) = spelled_on_disk(name.as_ref(), names.iter().cloned()) {
            let real = real.to_string_lossy();
            let disk = if dir.is_empty() {
                real.into_owned()
            } else {
                format!("{dir}/{real}")
            };
            renamed.push(CaseRename {
                path: p.clone(),
                disk,
            });
        }
    }
    CaseProblems { clashes, renamed }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spelling() {
        let names = || ["README.md", "src", "Docs"].map(OsString::from).into_iter();
        assert_eq!(
            spelled_on_disk("readme.md".as_ref(), names()),
            Some("README.md".into())
        );
        assert_eq!(spelled_on_disk("src".as_ref(), names()), Some("src".into()));
        assert_eq!(spelled_on_disk("nope".as_ref(), names()), None);
        // Two candidates (a case-sensitive disk): no guess.
        let two = ["A", "a2", "a"].map(OsString::from).into_iter();
        assert_eq!(spelled_on_disk("a".as_ref(), two), Some("a".into()));
    }

    #[test]
    fn finds_clashes_and_renames() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("docs")).unwrap();
        std::fs::write(dir.path().join("docs/Guide.md"), "x").unwrap();
        std::fs::write(dir.path().join("a.txt"), "x").unwrap();
        let paths: Vec<String> = ["a.txt", "docs/guide.md", "LICENSE", "license"]
            .map(String::from)
            .into();
        let p = problems(dir.path(), &paths);
        assert_eq!(
            p.clashes,
            [vec!["LICENSE".to_owned(), "license".to_owned()]]
        );
        assert_eq!(
            p.renamed,
            [CaseRename {
                path: "docs/guide.md".into(),
                disk: "docs/Guide.md".into()
            }]
        );
    }

    #[test]
    fn disk_case_keeps_missing_parts() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("Inner")).unwrap();
        let base = disk_case(dir.path());
        assert_eq!(
            disk_case(&base.join("Inner/missing")),
            base.join("Inner/missing")
        );
        if cfg!(any(target_os = "macos", windows)) {
            assert_eq!(disk_case(&base.join("inner")), base.join("Inner"));
        }
    }

    /// A part that is there but not in its folder's listing (short names on Windows):
    /// the parts after it are still corrected.
    #[cfg(windows)]
    #[test]
    fn disk_case_through_short_names() {
        let dir = tempfile::tempdir().unwrap();
        let long = dir.path().join("A long folder name");
        std::fs::create_dir_all(long.join("Inner")).unwrap();
        let mut buf = vec![0u16; 1024];
        let wide: Vec<u16> = std::os::windows::ffi::OsStrExt::encode_wide(long.as_os_str())
            .chain([0])
            .collect();
        // SAFETY: both buffers are valid for the lengths given.
        let n = unsafe { GetShortPathNameW(wide.as_ptr(), buf.as_mut_ptr(), buf.len() as u32) };
        if n == 0 || n as usize >= buf.len() {
            return; // Short names are off on this volume.
        }
        let short = PathBuf::from(String::from_utf16_lossy(&buf[..n as usize]));
        assert_eq!(
            disk_case(&short.join("inner")),
            disk_case(&short).join("Inner")
        );
    }

    #[cfg(windows)]
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetShortPathNameW(long: *const u16, short: *mut u16, len: u32) -> u32;
    }
}
