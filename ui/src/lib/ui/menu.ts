// Native context menus (and the title bar's app menu on Windows and Linux).
import { LogicalPosition } from '@tauri-apps/api/dpi';
import { CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu } from '@tauri-apps/api/menu';
import { zoom } from '../theme';

export type MenuEntry =
  /** `checked`: shown with a check mark (true) or room for one (false). */
  | { label: string; action: () => void; enabled?: boolean; accelerator?: string; checked?: boolean }
  | { label: string; items: MenuEntry[] }
  | 'separator';

type Item = MenuItem | CheckMenuItem | PredefinedMenuItem | Submenu;

type Closable = { close(): Promise<void> };

function build(entries: MenuEntry[], made: Closable[]): Promise<Item[]> {
  return Promise.all(
    entries.map(async (e): Promise<Item> => {
      const item = await (async (): Promise<Item> => {
        if (e === 'separator') return PredefinedMenuItem.new({ item: 'Separator' });
        if ('items' in e) return Submenu.new({ text: e.label, items: await build(e.items, made) });
        if (e.checked !== undefined)
          return CheckMenuItem.new({ text: e.label, checked: e.checked, enabled: e.enabled ?? true, accelerator: e.accelerator, action: e.action });
        return MenuItem.new({ text: e.label, enabled: e.enabled ?? true, accelerator: e.accelerator, action: e.action });
      })();
      made.push(item);
      return item;
    }),
  );
}

/** The last context menu and its items, freed when the next one opens. Not right after
 *  `popup`: on Linux it returns before an item is chosen, and the item's action must stay. */
let previous: Closable[] = [];

/** Show a menu at the mouse, or at `at` (window coordinates) for a button's menu. */
export async function popup(entries: MenuEntry[], at?: { x: number; y: number }) {
  const old = previous;
  previous = [];
  for (const r of old) void r.close().catch(() => {});
  const made: Closable[] = [];
  const menu = await Menu.new({ items: await build(entries, made) });
  made.push(menu);
  previous = made;
  // Page coordinates are zoomed by the text size setting; the menu wants window coordinates.
  await menu.popup(at ? new LogicalPosition(at.x * zoom, at.y * zoom) : undefined);
}
