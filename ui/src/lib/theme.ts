// Light/dark theme: the setting plus the system appearance decide which token set applies
// (app.css `[data-theme]`). The native window follows so the traffic lights match.
import { getCurrentWindow } from '@tauri-apps/api/window';
import type { ThemeSetting } from './settings.svelte';

export type Theme = 'light' | 'dark';

export const resolveTheme = (setting: ThemeSetting, systemDark: boolean): Theme =>
  setting === 'system' ? (systemDark ? 'dark' : 'light') : setting;

export const systemQuery = () => window.matchMedia('(prefers-color-scheme: dark)');

export function applyTheme(setting: ThemeSetting, systemDark: boolean) {
  document.documentElement.dataset.theme = resolveTheme(setting, systemDark);
  // `null` lets the window follow the system again.
  void getCurrentWindow()
    .setTheme(setting === 'system' ? null : setting)
    .catch(() => {});
}
