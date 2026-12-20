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
pub fn settings_save(
    app: tauri::AppHandle,
    config: State<'_, AppConfig>,
    settings: Settings,
) -> CmdResult<Settings> {
    let settings = settings.normalized();
    let shortcuts_changed = config.settings.read().shortcuts != settings.shortcuts;
    if let Some(paths) = &config.paths {
        settings
            .save(&paths.settings())
            .map_err(|e| CommandError::Other(e.to_string()))?;
    }
    *config.settings.write() = settings.clone();
    #[cfg(target_os = "macos")]
    if shortcuts_changed {
        let menu = crate::menu::build(&app).map_err(|e| CommandError::Other(e.to_string()))?;
        app.set_menu(menu)
            .map_err(|e| CommandError::Other(e.to_string()))?;
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (app, shortcuts_changed);
    Ok(settings)
}

/// Turn the menu bar's command shortcuts off (while Preferences records one; the menu bar
/// would take the keys first) and back on. macOS only: on Windows and Linux the UI matches
/// shortcuts itself.
#[tauri::command]
pub fn menu_shortcuts(app: tauri::AppHandle, enabled: bool) -> CmdResult<()> {
    #[cfg(target_os = "macos")]
    {
        let menu = crate::menu::build_with(&app, enabled)
            .map_err(|e| CommandError::Other(e.to_string()))?;
        app.set_menu(menu)
            .map_err(|e| CommandError::Other(e.to_string()))?;
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (app, enabled);
    Ok(())
}
