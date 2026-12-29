// Tool windows: blame, a file's history and the conflict resolver, each in its own window
// (like diff windows). They read the repository through the main window's open session,
// and ask the main window to show a commit with the `select-commit` event.
import { emitTo } from '@tauri-apps/api/event';
import { WebviewWindow } from '@tauri-apps/api/webviewWindow';
import type { RepoId } from '../ipc';

export type ToolParams =
  /** `rev: null` blames the working copy. */
  | { tool: 'blame'; repoId: RepoId; path: string; rev: string | null }
  | { tool: 'history'; repoId: RepoId; path: string }
  | { tool: 'merge'; repoId: RepoId; path: string };

export interface SelectCommit {
  repoId: RepoId;
  oid: string;
}

const TITLES: Record<ToolParams['tool'], string> = { blame: 'Blame', history: 'History', merge: 'Resolve Conflict' };

export async function openTool(params: ToolParams) {
  const query = new URLSearchParams({ view: 'tool', params: JSON.stringify(params) });
  const w = new WebviewWindow(`tool-${params.tool}-${Date.now()}`, {
    url: `index.html?${query}`,
    title: `${TITLES[params.tool]} — ${params.path}`,
    width: params.tool === 'merge' ? 1200 : 1100,
    height: 780,
    // Two sides, each with its buttons.
    minWidth: params.tool === 'merge' ? 760 : 520,
    minHeight: 320,
  });
  await new Promise<void>((resolve, reject) => {
    void w.once('tauri://created', () => resolve());
    void w.once('tauri://error', (e) => reject(new Error(String(e.payload))));
  });
}

/** Parameters when this page is a tool window, `null` otherwise. */
export function toolParams(search: string): ToolParams | null {
  const q = new URLSearchParams(search);
  if (q.get('view') !== 'tool') return null;
  try {
    const p = JSON.parse(q.get('params') ?? '');
    const ok = ['blame', 'history', 'merge'].includes(p?.tool) && typeof p.repoId === 'number' && typeof p.path === 'string';
    if (!ok) return null;
    return p.tool === 'blame' ? { ...p, rev: p.rev ?? null } : p;
  } catch {
    return null;
  }
}

/** Show a commit in the main window's commit list. */
export function selectInMain(repoId: RepoId, oid: string) {
  void emitTo<SelectCommit>('main', 'select-commit', { repoId, oid });
}
