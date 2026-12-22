// Pure helpers for Local Changes.
import type { StatusFile } from '../ipc';

export interface Pick {
  path: string;
  staged: boolean;
}

/**
 * The file to show after the lists changed. Keeps the pick if it is still there; a file that
 * moved to the other list (staged or unstaged whole) is followed there; otherwise the first
 * file of the same list, then of the other one.
 */
export function pickAfterChange(pick: Pick | null, unstaged: StatusFile[], staged: StatusFile[]): Pick | null {
  const list = (s: boolean) => (s ? staged : unstaged);
  if (pick) {
    if (list(pick.staged).some((f) => f.path === pick.path)) return pick;
    if (list(!pick.staged).some((f) => f.path === pick.path)) return { path: pick.path, staged: !pick.staged };
  }
  const first = pick?.staged ?? false;
  for (const s of [first, !first]) {
    const f = list(s)[0];
    if (f) return { path: f.path, staged: s };
  }
  return null;
}

/** A path as a literal .gitignore pattern: glob characters and trailing spaces escaped. */
const literal = (p: string) => p.replace(/[[\]*?\\]/g, '\\$&').replace(/ +$/, (sp) => sp.replace(/ /g, '\\ '));

/** Patterns offered for ignoring an untracked file: itself, its extension, its folder. */
export function ignorePatterns(path: string): string[] {
  const out = [`/${literal(path)}`];
  const name = path.slice(path.lastIndexOf('/') + 1);
  const dot = name.lastIndexOf('.');
  if (dot > 0) out.push(`*${literal(name.slice(dot))}`);
  const slash = path.lastIndexOf('/');
  if (slash > 0) out.push(`/${literal(path.slice(0, slash))}/`);
  return out;
}

export function discardMessage(files: StatusFile[]): string {
  const untracked = files.filter((f) => f.status === 'untracked').length;
  const what = files.length === 1 ? `changes to “${files[0].path}”` : `changes to ${files.length} files`;
  const del =
    untracked === 0 ? '' : untracked === files.length ? ' Untracked files are deleted.' : ` ${untracked} untracked ${untracked === 1 ? 'file is' : 'files are'} deleted.`;
  return `Discard ${what}?${del} This can't be undone.`;
}
