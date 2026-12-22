//! Remembered state: recent repositories and the tabs to reopen (`state.json`).

use headspace_config::{AppState, BranchPrefs, Library, Paths};
use parking_lot::Mutex;
use tauri::State;

use crate::commands::{CmdResult, CommandError};

pub struct StateStore {
    paths: Option<Paths>,
    state: Mutex<AppState>,
}

impl StateStore {
    pub fn load() -> Self {
        let paths = Paths::resolve();
        let state = paths
            .as_ref()
            .map(|p| AppState::load(&p.state()))
            .unwrap_or_default();
        Self {
            paths,
            state: Mutex::new(state),
        }
    }

    fn update(&self, f: impl FnOnce(&mut AppState)) -> CmdResult<AppState> {
        let mut state = self.state.lock();
        f(&mut state);
        *state = state.clone().normalized();
        if let Some(p) = &self.paths {
            state
                .save(&p.state())
                .map_err(|e| CommandError::Other(e.to_string()))?;
        }
        Ok(state.clone())
    }

    pub fn branch_prefs(&self, path: &str) -> BranchPrefs {
        self.state
            .lock()
            .branches
            .get(path)
            .cloned()
            .unwrap_or_default()
    }

    pub fn save_branch_prefs(&self, path: &str, prefs: BranchPrefs) -> CmdResult<()> {
        self.update(|s| {
            s.branches.insert(path.to_owned(), prefs);
        })
        .map(drop)
    }

    pub fn touch_recent(&self, path: &str) {
        if let Err(e) = self.update(|s| s.touch_recent(path)) {
            tracing::warn!(error = %e, "could not save recent repositories");
        }
    }
}

#[tauri::command]
pub fn state_get(store: State<'_, StateStore>) -> AppState {
    store.state.lock().clone()
}

#[tauri::command]
pub fn state_save_tabs(
    store: State<'_, StateStore>,
    open_tabs: Vec<String>,
    active_tab: Option<usize>,
) -> CmdResult<AppState> {
    store.update(|s| {
        s.open_tabs = open_tabs;
        s.active_tab = active_tab;
    })
}

#[tauri::command]
pub fn recent_remove(store: State<'_, StateStore>, path: String) -> CmdResult<AppState> {
    store.update(|s| s.recent.retain(|p| *p != path))
}

#[tauri::command]
pub fn workspace_create(store: State<'_, StateStore>, name: String) -> CmdResult<AppState> {
    if name.trim().is_empty() {
        return Err(CommandError::Other("A workspace needs a name.".into()));
    }
    store.update(|s| {
        s.add_workspace(&name);
    })
}

#[tauri::command]
pub fn workspace_rename(
    store: State<'_, StateStore>,
    id: u32,
    name: String,
) -> CmdResult<AppState> {
    store.update(|s| {
        if let Some(w) = s.workspaces.iter_mut().find(|w| w.id == id) {
            w.name = name;
        }
    })
}

/// Switch to workspace `id`, keeping `open_tabs` and `active_tab` (the tabs open now) for the
/// one being left. The answer's `open_tabs` are the tabs to open.
#[tauri::command]
pub fn workspace_switch(
    store: State<'_, StateStore>,
    id: u32,
    open_tabs: Vec<String>,
    active_tab: Option<usize>,
) -> CmdResult<AppState> {
    let mut found = true;
    let state = store.update(|s| {
        s.open_tabs = open_tabs;
        s.active_tab = active_tab;
        found = s.switch_workspace(id);
    })?;
    if !found {
        return Err(CommandError::Other(
            "That workspace no longer exists.".into(),
        ));
    }
    Ok(state)
}

/// Delete a workspace (not the last one). Deleting the current one switches to another: the
/// answer's `open_tabs` are then the tabs to open.
#[tauri::command]
pub fn workspace_delete(
    store: State<'_, StateStore>,
    id: u32,
    open_tabs: Vec<String>,
    active_tab: Option<usize>,
) -> CmdResult<AppState> {
    store.update(|s| {
        s.open_tabs = open_tabs;
        s.active_tab = active_tab;
        s.remove_workspace(id);
    })
}

/// Replace the Repository Manager's folders and repositories.
#[tauri::command]
pub fn library_save(store: State<'_, StateStore>, library: Library) -> CmdResult<AppState> {
    store.update(|s| s.library = library)
}
