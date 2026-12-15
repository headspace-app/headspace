//! Settings commands. Settings are cached in memory and persisted under `Paths`.

use headspace_config::{LoadedSettings, Paths, Settings};
use parking_lot::{Mutex, RwLock};
use serde::Serialize;
use tauri::State;

use crate::commands::{CmdResult, CommandError};

pub struct AppConfig {
    paths: Option<Paths>,
    settings: RwLock<Settings>,
    load_warning: Mutex<Option<String>>,
}

impl AppConfig {
    pub fn settings(&self) -> Settings {
        self.settings.read().clone()
    }

    pub fn load() -> Self {
        let paths = Paths::resolve();
        let LoadedSettings { settings, warning } = match &paths {
            Some(p) => Settings::load(&p.settings()),
            None => LoadedSettings {
                settings: Settings::default(),
                warning: Some("No home directory found; settings won't be saved.".into()),
            },
        };
        if let Some(p) = &paths {
            tracing::info!(dir = %p.dir.display(), "config directory");
        }
        Self {
            paths,
            settings: RwLock::new(settings),
            load_warning: Mutex::new(warning),
        }
    }
}

#[derive(Serialize)]
pub struct SettingsResponse {
    settings: Settings,
    /// Set once, on the first read after a load problem.
    warning: Option<String>,
}

#[tauri::command]
pub fn settings_get(config: State<'_, AppConfig>) -> SettingsResponse {
    SettingsResponse {
        settings: config.settings.read().clone(),
        warning: config.load_warning.lock().take(),
    }
}

#[tauri::command]
pub fn settings_save(config: State<'_, AppConfig>, settings: Settings) -> CmdResult<Settings> {
    let settings = settings.normalized();
    if let Some(paths) = &config.paths {
        settings
            .save(&paths.settings())
            .map_err(|e| CommandError::Other(e.to_string()))?;
    }
    *config.settings.write() = settings.clone();
    Ok(settings)
}
