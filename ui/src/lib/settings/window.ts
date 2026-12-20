// The Preferences window: one at a time; opening it again brings it to the front.
import { WebviewWindow } from '@tauri-apps/api/webviewWindow';

export const PREFERENCES_LABEL = 'preferences';

export async function openPreferences() {
  const open = await WebviewWindow.getByLabel(PREFERENCES_LABEL);
  if (open) {
    await open.unminimize().catch(() => {});
    await open.setFocus();
    return;
  }
  const w = new WebviewWindow(PREFERENCES_LABEL, {
    url: 'index.html?view=preferences',
    title: 'Preferences',
    width: 760,
    height: 580,
    minWidth: 620,
    minHeight: 420,
    center: true,
  });
  await new Promise<void>((resolve, reject) => {
    void w.once('tauri://created', () => resolve());
    void w.once('tauri://error', (e) => reject(new Error(String(e.payload))));
  });
}

/** Whether this page is the Preferences window. */
export const isPreferencesWindow = (search: string) => new URLSearchParams(search).get('view') === 'preferences';
