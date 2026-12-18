// Confirmation for actions (native sheet). Destructive ones use the warning style.
import { ask } from '@tauri-apps/plugin-dialog';

export function confirmDanger(message: string, ok: string, title = 'Headspace'): Promise<boolean> {
  return ask(message, { title, kind: 'warning', okLabel: ok, cancelLabel: 'Cancel' });
}

export function confirmAction(message: string, ok: string, title = 'Headspace'): Promise<boolean> {
  return ask(message, { title, kind: 'info', okLabel: ok, cancelLabel: 'Cancel' });
}
