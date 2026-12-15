// Open a file's diff in its own window. The window shares the app's open repositories (they
// live in Rust), so it only needs the repository id, commit and file.
import { WebviewWindow } from '@tauri-apps/api/webviewWindow';
import type { FileChange } from '../ipc';

export interface DiffWindowParams {
  repoId: number;
  oid: string;
  file: FileChange;
}

export async function openDiffWindow(params: DiffWindowParams) {
  const query = new URLSearchParams({ view: 'diff', params: JSON.stringify(params) });
  const w = new WebviewWindow(`diff-${Date.now()}`, {
    url: `index.html?${query}`,
    title: params.file.path,
    width: 1100,
    height: 760,
    minWidth: 480,
    minHeight: 300,
  });
  await new Promise<void>((resolve, reject) => {
    void w.once('tauri://created', () => resolve());
    void w.once('tauri://error', (e) => reject(new Error(String(e.payload))));
  });
}

/** Parameters when this page is a diff window, `null` for the main window. */
export function diffWindowParams(search: string): DiffWindowParams | null {
  const q = new URLSearchParams(search);
  if (q.get('view') !== 'diff') return null;
  try {
    const p = JSON.parse(q.get('params') ?? '');
    return typeof p?.repoId === 'number' && typeof p?.oid === 'string' && typeof p?.file?.path === 'string' ? p : null;
  } catch {
    return null;
  }
}
