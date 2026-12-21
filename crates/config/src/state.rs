//! What the app remembers between launches: recent repositories and open tabs (`state.json`).

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::ConfigError;
use crate::atomic::write_atomic;

pub const STATE_VERSION: u32 = 1;
/// Recent repositories kept in the list.
pub const MAX_RECENT: usize = 30;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppState {
    pub version: u32,
    /// Repository paths, most recent first.
    pub recent: Vec<String>,
    /// Repository paths open in tabs, in tab order.
    pub open_tabs: Vec<String>,
    /// Index into `open_tabs`; `None` when the Repository Manager was active.
    pub active_tab: Option<usize>,
    /// The Repository Manager's repositories, in user folders.
    pub library: Library,
    /// Pinned and hidden branches, by repository path.
    pub branches: std::collections::BTreeMap<String, BranchPrefs>,
}

/// One repository's branch choices. Branches are full ref names (`refs/heads/main`,
/// `refs/remotes/origin/main`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct BranchPrefs {
    /// Shown at the top of their list.
    pub pinned: Vec<String>,
    /// Left out of the commit list.
    pub hidden: Vec<String>,
}

impl BranchPrefs {
    fn normalized(mut self) -> Self {
        for list in [&mut self.pinned, &mut self.hidden] {
            let mut seen = std::collections::HashSet::new();
            list.retain(|r| r.starts_with("refs/") && seen.insert(r.clone()));
        }
        self
    }

    pub fn is_empty(&self) -> bool {
        self.pinned.is_empty() && self.hidden.is_empty()
    }
}

/// Repositories the user keeps in the Repository Manager, grouped in folders (nested).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Library {
    pub folders: Vec<Folder>,
    pub repos: Vec<LibraryRepo>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Folder {
    pub id: u32,
    pub name: String,
    /// The folder it is in; `None` at the top.
    #[serde(default)]
    pub parent: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LibraryRepo {
    pub path: String,
    #[serde(default)]
    pub folder: Option<u32>,
}

impl Library {
    /// Drop duplicates and empty names, and move anything whose folder is missing (or
    /// whose parents loop) to the top.
    pub fn normalized(mut self) -> Self {
        let mut seen = std::collections::HashSet::new();
        self.folders
            .retain(|f| !f.name.trim().is_empty() && seen.insert(f.id));
        let ids: std::collections::HashSet<u32> = self.folders.iter().map(|f| f.id).collect();
        for f in &mut self.folders {
            if f.parent.is_some_and(|p| !ids.contains(&p) || p == f.id) {
                f.parent = None;
            }
        }
        // Break cycles: walk up from each folder; a revisit means a loop.
        let parents: std::collections::HashMap<u32, Option<u32>> =
            self.folders.iter().map(|f| (f.id, f.parent)).collect();
        for f in &mut self.folders {
            let mut visited = std::collections::HashSet::from([f.id]);
            let mut at = f.parent;
            while let Some(p) = at {
                if !visited.insert(p) {
                    f.parent = None;
                    break;
                }
                at = parents.get(&p).copied().flatten();
            }
        }
        let mut paths = std::collections::HashSet::new();
        self.repos
            .retain(|r| !r.path.is_empty() && paths.insert(r.path.clone()));
        for r in &mut self.repos {
            if r.folder.is_some_and(|f| !ids.contains(&f)) {
                r.folder = None;
            }
        }
        self
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            version: STATE_VERSION,
            recent: Vec::new(),
            open_tabs: Vec::new(),
            active_tab: None,
            library: Library::default(),
            branches: Default::default(),
        }
    }
}

impl AppState {
    /// Missing or unreadable state starts fresh: it is only a convenience.
    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|t| serde_json::from_str::<AppState>(&t).ok())
            .map(Self::normalized)
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<(), ConfigError> {
        let text = serde_json::to_string_pretty(self)?;
        write_atomic(path, text.as_bytes()).map_err(|source| ConfigError::Write {
            path: path.to_owned(),
            source,
        })
    }

    pub fn normalized(mut self) -> Self {
        let mut seen = std::collections::HashSet::new();
        self.recent
            .retain(|p| !p.is_empty() && seen.insert(p.clone()));
        self.recent.truncate(MAX_RECENT);
        if self.active_tab.is_some_and(|i| i >= self.open_tabs.len()) {
            self.active_tab = None;
        }
        self.library = std::mem::take(&mut self.library).normalized();
        self.branches = std::mem::take(&mut self.branches)
            .into_iter()
            .map(|(path, p)| (path, p.normalized()))
            .filter(|(path, p)| !path.is_empty() && !p.is_empty())
            .collect();
        self.version = STATE_VERSION;
        self
    }

    /// Move (or add) `path` to the top of the recent list.
    pub fn touch_recent(&mut self, path: &str) {
        self.recent.retain(|p| p != path);
        self.recent.insert(0, path.to_owned());
        self.recent.truncate(MAX_RECENT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recent_moves_to_top_without_duplicates() {
        let mut s = AppState::default();
        s.touch_recent("/a");
        s.touch_recent("/b");
        s.touch_recent("/a");
        assert_eq!(s.recent, ["/a", "/b"]);
        for i in 0..100 {
            s.touch_recent(&format!("/r{i}"));
        }
        assert_eq!(s.recent.len(), MAX_RECENT);
    }

    #[test]
    fn round_trips_and_tolerates_garbage() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("state.json");
        assert_eq!(AppState::load(&p), AppState::default());
        let s = AppState {
            recent: vec!["/x".into()],
            open_tabs: vec!["/x".into()],
            active_tab: Some(0),
            ..Default::default()
        };
        s.save(&p).unwrap();
        assert_eq!(AppState::load(&p), s);
        std::fs::write(&p, "{not json").unwrap();
        assert_eq!(AppState::load(&p), AppState::default());
    }

    #[test]
    fn library_repairs_bad_folders() {
        let f = |id, name: &str, parent| Folder {
            id,
            name: name.into(),
            parent,
        };
        let r = |path: &str, folder| LibraryRepo {
            path: path.into(),
            folder,
        };
        let lib = Library {
            folders: vec![
                f(1, "Work", None),
                f(2, "Client", Some(1)),
                f(3, "Loop a", Some(4)),
                f(4, "Loop b", Some(3)),
                f(5, "Orphan", Some(99)),
                f(1, "Duplicate id", None),
                f(6, "  ", None),
            ],
            repos: vec![
                r("/a", Some(2)),
                r("/a", None),
                r("/b", Some(6)),
                r("", None),
            ],
        }
        .normalized();
        let parents: Vec<(u32, Option<u32>)> =
            lib.folders.iter().map(|f| (f.id, f.parent)).collect();
        assert_eq!(parents[0..2], [(1, None), (2, Some(1))]);
        assert!(
            parents[2..4].iter().any(|(_, p)| p.is_none()),
            "a loop is broken"
        );
        assert_eq!(parents[4], (5, None));
        assert_eq!(lib.folders.len(), 5);
        assert_eq!(lib.repos, [r("/a", Some(2)), r("/b", None)]);
    }

    #[test]
    fn drops_out_of_range_active_tab() {
        let s = AppState {
            active_tab: Some(3),
            ..Default::default()
        }
        .normalized();
        assert_eq!(s.active_tab, None);
    }

    #[test]
    fn branch_prefs_drop_duplicates_and_empty_entries() {
        let mut s = AppState::default();
        s.branches.insert(
            "/repo".into(),
            BranchPrefs {
                pinned: vec![
                    "refs/heads/main".into(),
                    "refs/heads/main".into(),
                    "main".into(),
                ],
                hidden: vec!["refs/remotes/origin/old".into()],
            },
        );
        s.branches.insert("/empty".into(), BranchPrefs::default());
        let s = s.normalized();
        assert_eq!(s.branches.len(), 1);
        assert_eq!(s.branches["/repo"].pinned, ["refs/heads/main"]);
        assert_eq!(s.branches["/repo"].hidden, ["refs/remotes/origin/old"]);
    }
}
