// User settings. Mirrors crates/config/src/settings.rs (snake_case, as stored in settings.toml).
import * as ipc from './ipc';
import { broadcast } from './sync';

export type ThemeSetting = 'system' | 'light' | 'dark';

export interface Settings {
  schema_version: number;
  general: { auto_fetch_minutes: number; check_updates: boolean };
  appearance: { theme: ThemeSetting; font_size: number };
  git: { executable?: string | null; submodules?: SubmoduleSettings };
  tools: { terminal: string };
  /** Shortcuts changed from the defaults: command id → accelerator, '' for none. */
  shortcuts: Record<string, string>;
}

/** How far Headspace goes into submodules (see crates/config/src/settings.rs). */
export interface SubmoduleSettings {
  /** Update and clone submodules of submodules too. */
  recursive: boolean;
  /** Clone, pull, checkout and switch update submodules (`submodule.recurse`). */
  follow: boolean;
}

export const defaultSubmodules = (): SubmoduleSettings => ({ recursive: true, follow: false });

export const defaultSettings = (): Settings => ({
  schema_version: 1,
  general: { auto_fetch_minutes: 0, check_updates: true },
  appearance: { theme: 'system', font_size: 13 },
  git: {},
  tools: { terminal: '' },
  shortcuts: {},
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
    broadcast('settings', $state.snapshot(this.current));
  }
}

export const settings = new SettingsStore();
