// What a diff compares: a commit with its first parent, or a working-copy file (staged:
// HEAD → index; unstaged: index → working copy). Plain data, so diff windows get it too.
import * as ipc from '../ipc';
import type { DiffOptions, FileDiff, RepoId } from '../ipc';

export type DiffTarget =
  | { kind: 'commit'; repoId: RepoId; oid: string }
  | { kind: 'working'; repoId: RepoId; staged: boolean };

/** The file a diff is about (a commit's FileChange or a working-copy StatusFile). */
export interface DiffFile {
  path: string;
  oldPath: string | null;
  status: ipc.FileStatus;
}

export function loadDiff(t: DiffTarget, path: string, options: DiffOptions): Promise<FileDiff> {
  return t.kind === 'commit'
    ? ipc.repoFileDiff(t.repoId, t.oid, path, options)
    : ipc.repoWorkingDiff(t.repoId, path, t.staged, options);
}

export function loadBytes(t: DiffTarget, path: string, side: 'old' | 'new'): Promise<ArrayBuffer> {
  return t.kind === 'commit'
    ? ipc.repoBlobBytes(t.repoId, t.oid, path, side)
    : ipc.repoWorkingBytes(t.repoId, path, t.staged, side);
}

/** A key that changes whenever the target does (for keyed blocks and reloads). */
export const targetKey = (t: DiffTarget) =>
  t.kind === 'commit' ? `c:${t.repoId}:${t.oid}` : `w:${t.repoId}:${t.staged}`;
