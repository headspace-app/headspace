// User settings. Mirrors crates/config/src/settings.rs (snake_case, as stored in settings.toml).
import * as ipc from './ipc';
import { broadcast } from './sync';

export type ThemeSetting = 'system' | 'light' | 'dark';

/** Where a commit's details show in History: beside the list, or under it. */
export type CommitDetailsSetting = 'right' | 'below';

export interface Settings {
  schema_version: number;
  general: { auto_fetch_minutes: number; check_updates: boolean };
  appearance: { theme: ThemeSetting; font_size: number; commit_details: CommitDetailsSetting };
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
  appearance: { theme: 'system', font_size: 13, commit_details: 'right' },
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

  /** Show commit details on the right, or below, or (without `where`) the other one. */
  async setCommitDetails(where: CommitDetailsSetting = this.current.appearance.commit_details === 'right' ? 'below' : 'right') {
    const next = $state.snapshot(this.current) as Settings;
    next.appearance.commit_details = where;
    await this.save(next);
  }

  async save(next: Settings) {
    this.current = await ipc.settingsSave(next);
    broadcast('settings', $state.snapshot(this.current));
  }
}

export const settings = new SettingsStore();
