// Native context menus.
import { Menu, MenuItem, PredefinedMenuItem } from '@tauri-apps/api/menu';

export type MenuEntry = { label: string; action: () => void; enabled?: boolean } | 'separator';

export async function popup(entries: MenuEntry[]) {
  const items = await Promise.all(
    entries.map((e) =>
      e === 'separator'
        ? PredefinedMenuItem.new({ item: 'Separator' })
        : MenuItem.new({ text: e.label, enabled: e.enabled ?? true, action: e.action }),
    ),
  );
  const menu = await Menu.new({ items });
  await menu.popup();
}
