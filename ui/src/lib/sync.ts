// Keeping windows in step: each window (main, diff, tool, Preferences) has its own copy of
// settings, diff options and accounts. A change made in one is broadcast to all of them.
import { emit, listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';

export type SyncTopic = 'settings' | 'diff-prefs' | 'accounts';

interface Message<T> {
  from: string;
  value: T;
}

const here = () => getCurrentWindow().label;

/** Tell the other windows about a change. */
export function broadcast<T>(topic: SyncTopic, value: T) {
  try {
    void emit<Message<T>>(`sync:${topic}`, { from: here(), value }).catch(() => {});
  } catch {
    // Not in a Tauri window (tests).
  }
}

/** Apply changes made in other windows; returns a function that stops listening. */
export function follow<T>(topic: SyncTopic, apply: (value: T) => void): () => void {
  const me = here();
  const stop = listen<Message<T>>(`sync:${topic}`, (e) => {
    if (e.payload.from !== me) apply(e.payload.value);
  });
  return () => void stop.then((f) => f()).catch(() => {});
}
