// Menu and shortcut commands → actions. On macOS they come from the native menu bar
// (src-tauri/src/menu.rs emits `menu` events with these ids); on Windows and Linux the same
// list fills the title bar's menu button and its shortcuts are matched in the UI.
import { matchesAccelerator } from './accelerator';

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
      { id: 'settings', label: 'Settings…', accelerator: 'CmdOrCtrl+,' },
    ],
  },
  {
    label: 'View',
    items: [
      { id: 'quick-launch', label: 'Quick Launch…', accelerator: 'CmdOrCtrl+P' },
      { id: 'find', label: 'Search Commits…', accelerator: 'CmdOrCtrl+F' },
      { id: 'toggle-sidebar', label: 'Toggle Sidebar', accelerator: 'CmdOrCtrl+Alt+S' },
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
      null,
      { id: 'new-pull-request', label: 'Create Pull Request…' },
      null,
      { id: 'open-terminal', label: 'Open in Terminal', accelerator: 'CmdOrCtrl+Alt+T' },
    ],
  },
];

export const COMMANDS: Command[] = MENUS.flatMap((g) => g.items.filter((c): c is Command => c !== null));

/** The accelerator of a command, for tooltips. */
export function acceleratorOf(id: string): string | undefined {
  return COMMANDS.find((c) => c.id === id)?.accelerator;
}

/** The command a key press triggers (Windows and Linux). */
export function commandForKey(e: Parameters<typeof matchesAccelerator>[1], mac?: boolean): Command | undefined {
  return COMMANDS.find((c) => matchesAccelerator(c.accelerator, e, mac));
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
