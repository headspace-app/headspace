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

/// Replace the Repository Manager's folders and repositories.
#[tauri::command]
pub fn library_save(store: State<'_, StateStore>, library: Library) -> CmdResult<AppState> {
    store.update(|s| s.library = library)
}
