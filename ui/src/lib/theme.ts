// Light/dark theme: the setting plus the system appearance decide which token set applies
// (app.css `[data-theme]`). The native window follows so the traffic lights match.
import { getCurrentWebview } from '@tauri-apps/api/webview';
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

/** The text size setting's default; other sizes zoom the whole window by size / 13. */
export const BASE_FONT_SIZE = 13;
/** The window's zoom, for converting page coordinates to window coordinates (menus). */
export let zoom = 1;

export function applyFontSize(size: number) {
  const next = Math.min(2, Math.max(0.6, size / BASE_FONT_SIZE));
  if (next === zoom) return;
  zoom = next;
  void getCurrentWebview()
    .setZoom(next)
    .catch(() => {});
}
