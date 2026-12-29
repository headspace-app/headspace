use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::ConfigError;
use crate::atomic::{backup_invalid, write_atomic};

pub const SETTINGS_SCHEMA_VERSION: u32 = 1;

/// User settings, stored as `settings.toml`. Every field has a default, so partial or older
/// files load fine and unknown keys (from newer versions) are ignored.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub schema_version: u32,
    pub general: GeneralSettings,
    pub appearance: AppearanceSettings,
    pub git: GitSettings,
    pub tools: ToolsSettings,
    /// Shortcuts changed from the defaults: command id → accelerator (`CmdOrCtrl+Shift+O`),
    /// or empty for none.
    pub shortcuts: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GeneralSettings {
    /// Fetch open repositories in the background every this many minutes; 0 is off.
    pub auto_fetch_minutes: u32,
    /// Look for a new version once a day (release builds only).
    pub check_updates: bool,
}

impl Default for GeneralSettings {
    fn default() -> Self {
        Self {
            auto_fetch_minutes: 0,
            check_updates: true,
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            schema_version: SETTINGS_SCHEMA_VERSION,
            general: GeneralSettings::default(),
            appearance: AppearanceSettings::default(),
            git: GitSettings::default(),
            tools: ToolsSettings::default(),
            shortcuts: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppearanceSettings {
    pub theme: Theme,
    /// UI font size in points (code views follow it).
    pub font_size: f32,
    /// Where a commit's details show in History.
    pub commit_details: CommitDetails,
}

impl Default for AppearanceSettings {
    fn default() -> Self {
        Self {
            theme: Theme::System,
            font_size: 13.0,
            commit_details: CommitDetails::Right,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    /// Follow the macOS appearance.
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CommitDetails {
    /// Beside a two-line commit list.
    Right,
    /// Under a wide, one-line commit list.
    Below,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GitSettings {
    /// `git` executable to run; `None` finds it on `PATH`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub executable: Option<String>,
    pub submodules: SubmoduleSettings,
}

/// How far Headspace goes into submodules.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SubmoduleSettings {
    /// Updating and cloning also go into submodules of submodules (all levels); otherwise
    /// only the repository's own submodules.
    pub recursive: bool,
    /// Cloning, pulling, checking out and switching branches also update submodules
    /// (`submodule.recurse`); otherwise they are updated only when asked.
    pub follow: bool,
}

impl Default for SubmoduleSettings {
    fn default() -> Self {
        Self {
            recursive: true,
            follow: false,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ToolsSettings {
    /// The terminal the toolbar's Terminal button opens in the repository: an app name on
    /// macOS (`open -a`), a name or program on Windows and Linux. Empty: the platform's
    /// default (Terminal, Windows Terminal, or the first one found on Linux).
    pub terminal: String,
}

#[derive(Debug)]
pub struct LoadedSettings {
    pub settings: Settings,
    /// Shown to the user when the file could not be read or parsed.
    pub warning: Option<String>,
}

impl Settings {
    /// Clamp values to sane ranges so a hand-edited file can't break the UI.
    pub fn normalized(mut self) -> Self {
        let a = &mut self.appearance;
        a.font_size = if a.font_size.is_finite() {
            a.font_size.clamp(9.0, 24.0)
        } else {
            AppearanceSettings::default().font_size
        };
        if self
            .git
            .executable
            .as_deref()
            .is_some_and(|p| p.trim().is_empty())
        {
            self.git.executable = None;
        }
        self.general.auto_fetch_minutes = self.general.auto_fetch_minutes.min(24 * 60);
        self.shortcuts.retain(|id, accel| {
            !id.is_empty() && accel.len() < 64 && !accel.chars().any(char::is_control)
        });
        self.schema_version = SETTINGS_SCHEMA_VERSION;
        self
    }

    pub fn load(path: &Path) -> LoadedSettings {
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return LoadedSettings {
                    settings: Self::default(),
                    warning: None,
                };
            }
            Err(e) => {
                return LoadedSettings {
                    settings: Self::default(),
                    warning: Some(format!(
                        "Could not read {}: {e}. Using defaults.",
                        path.display()
                    )),
                };
            }
        };
        match toml::from_str::<Settings>(&text) {
            Ok(s) => LoadedSettings {
                settings: s.normalized(),
                warning: None,
            },
            Err(e) => {
                // Keep a copy: saving later would otherwise overwrite the user's file.
                let saved = backup_invalid(path)
                    .map(|p| format!(" A copy was saved to {}.", p.display()))
                    .unwrap_or_default();
                tracing::warn!(path = %path.display(), error = %e, "invalid settings file");
                LoadedSettings {
                    settings: Self::default(),
                    warning: Some(format!(
                        "{} is not valid ({e}). Using defaults.{saved}",
                        path.display()
                    )),
                }
            }
        }
    }

    pub fn save(&self, path: &Path) -> Result<(), ConfigError> {
        let text = toml::to_string_pretty(self)?;
        write_atomic(path, text.as_bytes()).map_err(|source| ConfigError::Write {
            path: path.to_owned(),
            source,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_file_gives_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let loaded = Settings::load(&dir.path().join("settings.toml"));
        assert_eq!(loaded.settings, Settings::default());
        assert!(loaded.warning.is_none());
    }

    #[test]
    fn round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        let mut s = Settings::default();
        s.appearance.theme = Theme::Dark;
        s.appearance.commit_details = CommitDetails::Below;
        s.git.executable = Some("/opt/homebrew/bin/git".into());
        s.save(&path).unwrap();
        assert_eq!(Settings::load(&path).settings, s);
    }

    #[test]
    fn partial_file_fills_defaults_and_clamps() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        std::fs::write(
            &path,
            "[appearance]\nfont_size = 400\n[git]\nexecutable = \" \"\n",
        )
        .unwrap();
        let s = Settings::load(&path).settings;
        assert_eq!(s.appearance.theme, Theme::System);
        assert_eq!(s.appearance.font_size, 24.0);
        assert_eq!(s.git.executable, None);
    }

    #[test]
    fn invalid_file_is_backed_up() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        std::fs::write(&path, "appearance = 3").unwrap();
        let loaded = Settings::load(&path);
        assert_eq!(loaded.settings, Settings::default());
        assert!(loaded.warning.unwrap().contains("not valid"));
        assert!(dir.path().join("settings.toml.invalid").exists());
    }
}
