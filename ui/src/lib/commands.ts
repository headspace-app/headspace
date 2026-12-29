// Menu and shortcut commands → actions. On macOS they come from the native menu bar
// (src-tauri/src/menu.rs emits `menu` events with these ids); on Windows and Linux the same
// list fills the title bar's menu button and its shortcuts are matched in the UI.
import { matchesAccelerator, validAccelerator } from './accelerator';
import { settings } from './settings.svelte';

/** Command id → accelerator, '' for none: the user's changes to the defaults. */
export type Shortcuts = Record<string, string>;

export type CommandHandlers = Record<string, () => void>;

export interface Command {
  id: string;
  label: string;
  accelerator?: string;
}

export interface CommandGroup {
  label: string;
  /** `null` is a separator. */
  items: (Command | null)[];
}

/** The app's menus, as in src-tauri/src/menu.rs (a test keeps them the same). */
export const MENUS: CommandGroup[] = [
  {
    label: 'File',
    items: [
      { id: 'new-tab', label: 'New Tab', accelerator: 'CmdOrCtrl+T' },
      { id: 'open-repository', label: 'Open Repository…', accelerator: 'CmdOrCtrl+O' },
      { id: 'clone-repository', label: 'Clone Repository…', accelerator: 'CmdOrCtrl+Shift+N' },
      { id: 'close-tab', label: 'Close Tab', accelerator: 'CmdOrCtrl+W' },
      null,
      { id: 'settings', label: 'Preferences…', accelerator: 'CmdOrCtrl+,' },
      { id: 'check-updates', label: 'Check for Updates…' },
    ],
  },
  {
    label: 'View',
    items: [
      { id: 'show-changes', label: 'Local Changes', accelerator: 'CmdOrCtrl+1' },
      { id: 'show-history', label: 'History', accelerator: 'CmdOrCtrl+2' },
      { id: 'quick-launch', label: 'Quick Launch…', accelerator: 'CmdOrCtrl+P' },
      { id: 'find', label: 'Search Commits…', accelerator: 'CmdOrCtrl+F' },
      { id: 'toggle-sidebar', label: 'Toggle Sidebar', accelerator: 'CmdOrCtrl+Alt+S' },
      { id: 'toggle-details', label: 'Switch Commit Details Right/Below' },
    ],
  },
  {
    label: 'Repository',
    items: [
      { id: 'fetch', label: 'Fetch…', accelerator: 'CmdOrCtrl+Shift+F' },
      { id: 'pull', label: 'Pull…', accelerator: 'CmdOrCtrl+Shift+L' },
      { id: 'push', label: 'Push…', accelerator: 'CmdOrCtrl+Shift+P' },
      { id: 'sync', label: 'Sync' },
      null,
      { id: 'new-branch', label: 'New Branch…', accelerator: 'CmdOrCtrl+Shift+B' },
      { id: 'stash', label: 'Stash Changes…', accelerator: 'CmdOrCtrl+Shift+S' },
      { id: 'git-flow', label: 'Git Flow…' },
      null,
      { id: 'new-pull-request', label: 'Create Pull Request…' },
      null,
      { id: 'open-terminal', label: 'Open in Terminal', accelerator: 'CmdOrCtrl+Alt+T' },
      { id: 'repo-identity', label: 'Name and Email…' },
    ],
  },
];

export const COMMANDS: Command[] = MENUS.flatMap((g) => g.items.filter((c): c is Command => c !== null));

/** A command's shortcut: the user's (set in Preferences), else the default. */
export function acceleratorOf(id: string, shortcuts: Shortcuts = settings.current.shortcuts ?? {}): string | undefined {
  if (id in shortcuts) return shortcuts[id] || undefined;
  return COMMANDS.find((c) => c.id === id)?.accelerator;
}

/** The command a key press triggers (Windows and Linux). */
export function commandForKey(
  e: Parameters<typeof matchesAccelerator>[1],
  mac?: boolean,
  shortcuts: Shortcuts = settings.current.shortcuts ?? {},
): Command | undefined {
  return COMMANDS.find((c) => matchesAccelerator(acceleratorOf(c.id, shortcuts), e, mac));
}

/** Another command that already has `accel`. */
export function shortcutConflict(id: string, accel: string, shortcuts: Shortcuts): Command | undefined {
  const norm = (a: string) => a.toLowerCase().split('+').sort().join('+');
  return COMMANDS.find((c) => c.id !== id && acceleratorOf(c.id, shortcuts) !== undefined && norm(acceleratorOf(c.id, shortcuts)!) === norm(accel));
}

/** Give `id` the shortcut `accel` (undefined: back to the default; '' none), taking it away
 *  from a command that had it. Only differences from the defaults are kept. */
export function setShortcut(shortcuts: Shortcuts, id: string, accel: string | undefined): Shortcuts {
  const next = { ...shortcuts };
  const taken = accel ? shortcutConflict(id, accel, next) : undefined;
  if (taken) next[taken.id] = '';
  const def = COMMANDS.find((c) => c.id === id)?.accelerator ?? '';
  if (accel === undefined || accel === def) delete next[id];
  else next[id] = accel;
  // A command whose shortcut was taken but is back to its default doesn't need an entry.
  for (const c of COMMANDS) if (next[c.id] === (c.accelerator ?? '') && c.id !== id) delete next[c.id];
  return next;
}

/**
 * Shortcuts read from a file, as the user's changes: unknown commands and keys that aren't
 * valid shortcuts are left out (and counted), and two commands with the same keys keep the
 * later one.
 */
export function importShortcuts(raw: Record<string, unknown>): { shortcuts: Shortcuts; skipped: number } {
  let next: Shortcuts = {};
  let skipped = 0;
  for (const [id, accel] of Object.entries(raw)) {
    if (!COMMANDS.some((c) => c.id === id) || typeof accel !== 'string' || (accel !== '' && !validAccelerator(accel))) {
      skipped++;
      continue;
    }
    next = setShortcut(next, id, accel);
  }
  return { shortcuts: next, skipped };
}

/** Run the handler for `id`; returns false for ids that have no action yet. */
export function runCommand(handlers: CommandHandlers, id: string): boolean {
  const handler = handlers[id];
  if (!handler) {
    console.info(`command not available yet: ${id}`);
    return false;
  }
  handler();
  return true;
}
