// Confirmation for destructive actions (native sheet).
import { ask } from '@tauri-apps/plugin-dialog';

export function confirmDanger(message: string, ok: string, title = 'Headspace'): Promise<boolean> {
  return ask(message, { title, kind: 'warning', okLabel: ok, cancelLabel: 'Cancel' });
}
