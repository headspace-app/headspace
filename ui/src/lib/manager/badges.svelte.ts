// The repository list's status badges: each repository's branch, commits to push and pull,
// and changed files. Read in the background, at most every 15 seconds unless asked.
import { SvelteMap } from 'svelte/reactivity';
import * as ipc from '../ipc';
import type { RepoBadge } from '../ipc';

class Badges {
  map = new SvelteMap<string, RepoBadge>();
  #at = 0;
  #loading = false;

  async load(paths: string[], force = false) {
    if (this.#loading || !paths.length || (!force && Date.now() - this.#at < 15_000)) return;
    this.#loading = true;
    this.#at = Date.now();
    try {
      for (const b of await ipc.reposStatus([...new Set(paths)])) this.map.set(b.path, b);
    } catch {
      // Badges are a convenience: leave the old ones.
    } finally {
      this.#loading = false;
    }
  }
}

export const badges = new Badges();

/** The badge's tooltip: where the repository is at. */
export function badgeText(b: RepoBadge): string {
  if (b.missing) return 'Not found: the folder was moved or deleted';
  const parts = [b.detached ? 'Detached HEAD' : `On ${b.branch ?? '?'}`];
  if (b.ahead) parts.push(`${b.ahead} to push`);
  if (b.behind) parts.push(`${b.behind} to pull`);
  if (b.changes) parts.push(`${b.changes} changed ${b.changes === 1 ? 'file' : 'files'}`);
  if (b.busy) parts.push('an operation is in progress');
  return parts.join(' · ');
}
