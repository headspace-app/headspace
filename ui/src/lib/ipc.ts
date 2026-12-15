// Typed wrappers over the Rust commands (src-tauri/src/commands.rs, config.rs).
import { invoke } from '@tauri-apps/api/core';
import type { Settings } from './settings.svelte';

export interface AppInfo {
  name: string;
  version: string;
}

export const appInfo = () => invoke<AppInfo>('app_info');
export const settingsGet = () => invoke<{ settings: Settings; warning: string | null }>('settings_get');
export const settingsSave = (settings: Settings) => invoke<Settings>('settings_save', { settings });
