//! Everything Headspace stores on disk (except secrets, which will live in the Keychain).
//!
//! Files live in `~/Library/Application Support/Headspace/` (`%APPDATA%\Headspace` on
//! Windows). Set `HEADSPACE_CONFIG_DIR` to use another directory (tests, dev profiles).

mod atomic;
mod settings;
mod state;

use std::path::PathBuf;

pub use atomic::write_atomic;
pub use settings::{
    AppearanceSettings, GitSettings, LoadedSettings, SETTINGS_SCHEMA_VERSION, Settings, Theme,
};
pub use state::{AppState, MAX_RECENT, STATE_VERSION};

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("could not write {path}: {source}")]
    Write {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("could not serialize: {0}")]
    Toml(#[from] toml::ser::Error),
    #[error("could not serialize state: {0}")]
    Json(#[from] serde_json::Error),
}

#[derive(Debug, Clone)]
pub struct Paths {
    pub dir: PathBuf,
}

impl Paths {
    pub fn resolve() -> Option<Self> {
        if let Some(dir) = std::env::var_os("HEADSPACE_CONFIG_DIR") {
            return Some(Self { dir: dir.into() });
        }
        // ~/Library/Application Support/Headspace on macOS, %APPDATA%\Headspace on Windows,
        // $XDG_CONFIG_HOME/Headspace (~/.config/Headspace) on Linux.
        directories::BaseDirs::new().map(|b| Self {
            dir: b.config_dir().join("Headspace"),
        })
    }

    pub fn settings(&self) -> PathBuf {
        self.dir.join("settings.toml")
    }

    pub fn state(&self) -> PathBuf {
        self.dir.join("state.json")
    }
}
