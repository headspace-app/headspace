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
    /// Repository paths open in tabs (in the current workspace), in tab order.
    pub open_tabs: Vec<String>,
    /// Index into `open_tabs`; `None` when the Repository Manager was active.
    pub active_tab: Option<usize>,
    /// Named sets of tabs to switch between. The current one's tabs are `open_tabs` and
    /// `active_tab`; the others keep theirs here.
    pub workspaces: Vec<Workspace>,
    /// The current workspace's id.
    pub workspace: u32,
    /// The Repository Manager's repositories, in user folders.
    pub library: Library,
    /// Pinned and hidden branches, by repository path.
    pub branches: std::collections::BTreeMap<String, BranchPrefs>,
}

/// A workspace (its fields are snake_case in `state.json`, like the rest of it).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Workspace {
    pub id: u32,
    pub name: String,
    /// Its tabs while it isn't the current workspace (see `AppState::open_tabs`).
    #[serde(default)]
    pub open_tabs: Vec<String>,
    #[serde(default)]
    pub active_tab: Option<usize>,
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
            workspaces: vec![Workspace {
                id: 1,
                name: "Default".into(),
                open_tabs: Vec::new(),
                active_tab: None,
            }],
            workspace: 1,
        }
    }
}

impl AppState {
    /// Missing state starts fresh. Damaged state: the previous version, keeping a copy of
    /// the damaged file (workspaces and the repository list matter).
    pub fn load(path: &Path) -> Self {
        crate::atomic::read_json::<AppState>(path)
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
        self.normalize_workspaces();
        self.version = STATE_VERSION;
        self
    }

    /// At least one workspace, unique ids and names present, the current one existing, and
    /// no tabs kept aside for the current one (its tabs are `open_tabs`).
    fn normalize_workspaces(&mut self) {
        let mut seen = std::collections::HashSet::new();
        self.workspaces.retain(|w| seen.insert(w.id));
        for w in &mut self.workspaces {
            w.name = w.name.trim().to_owned();
            if w.name.is_empty() {
                w.name = format!("Workspace {}", w.id);
            }
            if w.active_tab.is_some_and(|i| i >= w.open_tabs.len()) {
                w.active_tab = None;
            }
        }
        if self.workspaces.is_empty() {
            self.workspaces.push(Workspace {
                id: 1,
                name: "Default".into(),
                open_tabs: Vec::new(),
                active_tab: None,
            });
        }
        if !self.workspaces.iter().any(|w| w.id == self.workspace) {
            self.workspace = self.workspaces[0].id;
        }
        let current = self.workspace;
        if let Some(w) = self.workspaces.iter_mut().find(|w| w.id == current) {
            w.open_tabs.clear();
            w.active_tab = None;
        }
    }

    /// Add a workspace (without switching to it); returns its id.
    pub fn add_workspace(&mut self, name: &str) -> u32 {
        let id = self.workspaces.iter().map(|w| w.id).max().unwrap_or(0) + 1;
        self.workspaces.push(Workspace {
            id,
            name: name.trim().to_owned(),
            open_tabs: Vec::new(),
            active_tab: None,
        });
        id
    }

    /// Make `id` the current workspace: the current tabs are kept aside and its tabs become
    /// `open_tabs`. False when there is no such workspace.
    pub fn switch_workspace(&mut self, id: u32) -> bool {
        if id == self.workspace {
            return true;
        }
        let Some(to) = self.workspaces.iter().position(|w| w.id == id) else {
            return false;
        };
        let tabs = std::mem::take(&mut self.workspaces[to].open_tabs);
        let active = self.workspaces[to].active_tab.take();
        let current = self.workspace;
        if let Some(w) = self.workspaces.iter_mut().find(|w| w.id == current) {
            w.open_tabs = std::mem::replace(&mut self.open_tabs, tabs);
            w.active_tab = std::mem::replace(&mut self.active_tab, active);
        } else {
            self.open_tabs = tabs;
            self.active_tab = active;
        }
        self.workspace = id;
        true
    }

    /// Remove a workspace other than the last one; removing the current one switches to the
    /// first of the others.
    pub fn remove_workspace(&mut self, id: u32) -> bool {
        if self.workspaces.len() <= 1 || !self.workspaces.iter().any(|w| w.id == id) {
            return false;
        }
        if id == self.workspace {
            let other = self.workspaces.iter().find(|w| w.id != id).map(|w| w.id);
            if let Some(o) = other {
                self.switch_workspace(o);
            }
        }
        self.workspaces.retain(|w| w.id != id);
        true
    }

    /// Move (or add) `path` to the top of the recent list.
    pub fn touch_recent(&mut self, path: &str) {
        // On macOS and Windows `~/Code/App` and `~/code/app` are one folder: keep the newest
        // spelling (repositories now open with the names on disk).
        let same = |p: &str| {
            p == path
                || (cfg!(any(target_os = "macos", windows))
                    && p.to_lowercase() == path.to_lowercase())
        };
        self.recent.retain(|p| !same(p));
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
    fn workspaces_keep_their_own_tabs() {
        let mut s = AppState {
            open_tabs: vec!["/a".into(), "/b".into()],
            active_tab: Some(1),
            ..Default::default()
        }
        .normalized();
        assert_eq!((s.workspace, s.workspaces[0].name.as_str()), (1, "Default"));
        let work = s.add_workspace(" Work ");
        assert!(s.switch_workspace(work));
        assert_eq!((s.open_tabs.len(), s.active_tab), (0, None));
        s.open_tabs = vec!["/c".into()];
        assert!(s.switch_workspace(1));
        assert_eq!(
            (s.open_tabs.clone(), s.active_tab),
            (vec!["/a".to_owned(), "/b".to_owned()], Some(1))
        );
        assert_eq!(s.workspaces[1].open_tabs, ["/c"]);
        assert!(!s.switch_workspace(42));

        // Removing the current one switches to another; the last one stays.
        assert!(s.remove_workspace(1));
        assert_eq!(
            (s.workspace, s.open_tabs.clone()),
            (work, vec!["/c".to_owned()])
        );
        assert!(!s.remove_workspace(work));
        let s = s.normalized();
        assert_eq!(s.workspaces.len(), 1);
        assert!(s.workspaces[0].open_tabs.is_empty());
    }

    #[test]
    fn old_state_gets_a_default_workspace() {
        let s: AppState =
            serde_json::from_str(r#"{"version": 1, "open_tabs": ["/a"], "workspaces": []}"#)
                .unwrap();
        let s = s.normalized();
        assert_eq!(
            (s.workspace, s.workspaces.len(), s.open_tabs.len()),
            (1, 1, 1)
        );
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
