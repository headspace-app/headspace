// User settings. Mirrors crates/config/src/settings.rs (snake_case, as stored in settings.toml).
import * as ipc from './ipc';

export type ThemeSetting = 'system' | 'light' | 'dark';

export interface Settings {
  schema_version: number;
  appearance: { theme: ThemeSetting; font_size: number };
  git: { executable?: string | null };
  tools: { terminal: string };
}

export const defaultSettings = (): Settings => ({
  schema_version: 1,
  appearance: { theme: 'system', font_size: 13 },
  git: {},
  tools: { terminal: 'Terminal' },
});

class SettingsStore {
  current = $state<Settings>(defaultSettings());
  /** A load problem to show once (invalid settings file etc.). */
  warning = $state<string | null>(null);

  async load() {
    const { settings, warning } = await ipc.settingsGet();
    this.current = settings;
    this.warning = warning;
  }

  async save(next: Settings) {
    this.current = await ipc.settingsSave(next);
  }
}

export const settings = new SettingsStore();
