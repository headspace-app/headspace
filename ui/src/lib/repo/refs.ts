// Pure helpers about branches and remotes.
import type { RemoteRefs } from '../ipc';

/** Split `origin/feature/x` into remote and branch, matching the longest remote name. */
export function splitRemoteBranch(full: string, remotes: Pick<RemoteRefs, 'name'>[]): { remote: string; branch: string } | null {
  const r = remotes
    .filter((x) => full.startsWith(`${x.name}/`))
    .sort((a, b) => b.name.length - a.name.length)[0];
  return r ? { remote: r.name, branch: full.slice(r.name.length + 1) } : null;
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
