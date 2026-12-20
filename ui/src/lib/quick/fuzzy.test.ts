import { describe, expect, it } from 'vitest';
import { fuzzy, highlight } from './fuzzy';

const rank = (q: string, items: string[]) =>
  items
    .map((t) => ({ t, m: fuzzy(q, t) }))
    .filter((x) => x.m)
    .sort((a, b) => b.m!.score - a.m!.score)
    .map((x) => x.t);

describe('fuzzy', () => {
  it('matches characters in order', () => {
    expect(fuzzy('nb', 'New Branch…')?.indices).toEqual([0, 4]);
    expect(fuzzy('xyz', 'New Branch')).toBeNull();
    expect(fuzzy('', 'anything')).toEqual({ score: 0, indices: [] });
  });

  it('ranks substrings, word starts and short texts first', () => {
    expect(rank('push', ['Push…', 'Stash Changes…', 'Open in Terminal'])).toEqual(['Push…']);
    expect(rank('fetch', ['src/fetcher.ts', 'Fetch…'])[0]).toBe('Fetch…');
    expect(rank('ui/app', ['ui/src/App.svelte', 'crates/app/ui.rs', 'ui/app.css'])[0]).toBe('ui/app.css');
    expect(rank('rv', ['src/lib/repo/RepoView.svelte', 'src/lib/drivers.ts'])[0]).toBe('src/lib/repo/RepoView.svelte');
  });

  it('highlights the matched characters', () => {
    expect(highlight('Fetch', [0, 1])).toEqual([
      { text: 'Fe', on: true },
      { text: 'tch', on: false },
    ]);
  });
});
