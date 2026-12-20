// Native context menus (and the title bar's app menu on Windows and Linux).
import { LogicalPosition } from '@tauri-apps/api/dpi';
import { Menu, MenuItem, PredefinedMenuItem, Submenu } from '@tauri-apps/api/menu';
import { zoom } from '../theme';

export type MenuEntry =
  | { label: string; action: () => void; enabled?: boolean; accelerator?: string }
  | { label: string; items: MenuEntry[] }
  | 'separator';

type Item = MenuItem | PredefinedMenuItem | Submenu;

function build(entries: MenuEntry[]): Promise<Item[]> {
  return Promise.all(
    entries.map(async (e): Promise<Item> => {
      if (e === 'separator') return PredefinedMenuItem.new({ item: 'Separator' });
      if ('items' in e) return Submenu.new({ text: e.label, items: await build(e.items) });
      return MenuItem.new({ text: e.label, enabled: e.enabled ?? true, accelerator: e.accelerator, action: e.action });
    }),
  );
}

/** Show a menu at the mouse, or at `at` (window coordinates) for a button's menu. */
export async function popup(entries: MenuEntry[], at?: { x: number; y: number }) {
  const menu = await Menu.new({ items: await build(entries) });
  // Page coordinates are zoomed by the text size setting; the menu wants window coordinates.
  await menu.popup(at ? new LogicalPosition(at.x * zoom, at.y * zoom) : undefined);
}
