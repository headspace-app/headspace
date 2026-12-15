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
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            version: STATE_VERSION,
            recent: Vec::new(),
            open_tabs: Vec::new(),
            active_tab: None,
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
    fn drops_out_of_range_active_tab() {
        let s = AppState {
            active_tab: Some(3),
            ..Default::default()
        }
        .normalized();
        assert_eq!(s.active_tab, None);
    }
}
