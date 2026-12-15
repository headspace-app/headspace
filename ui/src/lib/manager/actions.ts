// Open a repository folder chosen in the system dialog.
import { open } from '@tauri-apps/plugin-dialog';
import { workspace } from '../workspace.svelte';

export async function chooseAndOpen() {
  const path = await open({ directory: true, multiple: false, title: 'Open Repository' });
  if (typeof path === 'string') await workspace.openRepository(path);
}
