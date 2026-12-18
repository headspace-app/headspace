import { describe, expect, it } from 'vitest';
import type { Refs } from '../ipc';
import { branchRows, isStale } from './branches';

const last = (time: number) => ({ summary: 's', author: 'a', time });
const refs = {
  branches: [
    { name: 'a-old', oid: '1', isHead: false, upstream: null, upstreamGone: false, ahead: 0, behind: 0, last: last(100) },
    { name: 'main', oid: '2', isHead: true, upstream: 'origin/main', upstreamGone: false, ahead: 1, behind: 0, last: last(300) },
  ],
  remotes: [{ name: 'origin', url: null, branches: [{ name: 'main', fullName: 'origin/main', oid: '2', last: last(200) }] }],
  tags: [],
  stashes: [],
  submodules: [],
  worktrees: [],
} as Refs;

describe('branchRows', () => {
  it('sorts by recency or keeps name order', () => {
    expect(branchRows(refs, '', 'recent').local.map((r) => r.name)).toEqual(['main', 'a-old']);
    expect(branchRows(refs, '', 'name').local.map((r) => r.name)).toEqual(['a-old', 'main']);
  });
  it('filters local and remote names', () => {
    const rows = branchRows(refs, 'MAIN', 'name');
    expect(rows.local.map((r) => r.name)).toEqual(['main']);
    expect(rows.remote.map((r) => r.name)).toEqual(['origin/main']);
  });
  it('marks old branches stale', () => {
    expect(isStale(last(0), 100 * 86400)).toBe(true);
    expect(isStale(last(0), 10 * 86400)).toBe(false);
    expect(isStale(null)).toBe(false);
  });
});
