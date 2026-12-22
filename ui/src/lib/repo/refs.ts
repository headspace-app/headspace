// Pure helpers about branches and remotes.
import type { RemoteRefs } from '../ipc';

/** Split `origin/feature/x` into remote and branch, matching the longest remote name. */
export function splitRemoteBranch(full: string, remotes: Pick<RemoteRefs, 'name'>[]): { remote: string; branch: string } | null {
  const r = remotes
    .filter((x) => full.startsWith(`${x.name}/`))
    .sort((a, b) => b.name.length - a.name.length)[0];
  return r ? { remote: r.name, branch: full.slice(r.name.length + 1) } : null;
}

/**
 * Why `name` can't sit beside the `existing` branches (or tags) on a disk that ignores case
 * (macOS, Windows), or null. Git keeps refs as files there, so `Feature` and `feature`, or
 * `Feature/a` and `feature/b` (one folder), get mixed up once they aren't packed.
 */
export function refCaseClash(name: string, existing: string[], except?: string): string | null {
  const parts = name.trim().split('/');
  for (const other of existing) {
    if (other === except || other === name.trim()) continue;
    const theirs = other.split('/');
    for (let i = 0; i < Math.min(parts.length, theirs.length); i++) {
      const a = parts[i];
      const b = theirs[i];
      if (a === b) continue;
      if (a.toLowerCase() !== b.toLowerCase()) break;
      const whole = i === parts.length - 1 && i === theirs.length - 1;
      return whole
        ? `“${other}” exists, differing only in case: on macOS and Windows git can't keep the two apart.`
        : `“${other}” spells the folder “${b}” as “${a}”: on macOS and Windows that is one folder, so use “${b}”.`;
    }
  }
  return null;
}

/** Why a branch or tag name is invalid (a short subset of git's rules), or null. */
export function refNameProblem(name: string): string | null {
  const n = name.trim();
  if (!n) return 'Enter a name.';
  if (/\s/.test(n)) return 'Names cannot contain spaces.';
  if (n.startsWith('-')) return 'Names cannot start with “-”.';
  if (/[~^:?*[\\]|\.\.|@\{|\/\/|\.lock$|\/$|\.$/.test(n) || n.startsWith('/') || n === '@')
    return 'That is not a valid name for git.';
  return null;
}

/** Git's "local changes would be overwritten" refusal, which a stash can get around. */
export const blockedByLocalChanges = (message: string) =>
  /would be overwritten|commit your changes or stash them|Please commit or stash/i.test(message);
