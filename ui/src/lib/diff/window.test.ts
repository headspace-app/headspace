import { describe, expect, it } from 'vitest';
import { diffWindowParams } from './window';

describe('diffWindowParams', () => {
  const params = {
    repoId: 2,
    oid: 'abc',
    file: { path: 'a b/ü.txt', oldPath: null, status: 'modified', additions: 1, deletions: 0, binary: false },
  };

  it('round-trips through the query string', () => {
    const q = new URLSearchParams({ view: 'diff', params: JSON.stringify(params) });
    expect(diffWindowParams(`?${q}`)).toEqual(params);
  });

  it('is null for the main window or bad input', () => {
    expect(diffWindowParams('')).toBeNull();
    expect(diffWindowParams('?view=diff&params=%7Bnope')).toBeNull();
    expect(diffWindowParams('?view=diff&params=%7B%7D')).toBeNull();
  });
});
