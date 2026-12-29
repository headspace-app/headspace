// The Preferences window: one at a time; opening it again brings it to the front.
import { LogicalPosition } from '@tauri-apps/api/dpi';
import { WebviewWindow } from '@tauri-apps/api/webviewWindow';
import { isMac } from '../platform';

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
    width: 780,
    height: 600,
    minWidth: 660,
    minHeight: 420,
    center: true,
    // macOS: the sidebar reaches the top, under the traffic lights, as in the main window.
    ...(isMac && { titleBarStyle: 'overlay' as const, hiddenTitle: true, trafficLightPosition: new LogicalPosition(18, 24) }),
  });
  await new Promise<void>((resolve, reject) => {
    void w.once('tauri://created', () => resolve());
    void w.once('tauri://error', (e) => reject(new Error(String(e.payload))));
  });
}

/** Whether this page is the Preferences window. */
export const isPreferencesWindow = (search: string) => new URLSearchParams(search).get('view') === 'preferences';
