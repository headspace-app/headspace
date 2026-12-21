import { describe, expect, it } from 'vitest';
import type { Blame } from '../ipc';
import { ages, runStarts } from './blame';

const commit = (oid: string, time: number) => ({ oid, authorName: 'A', authorEmail: 'a@x', time, summary: oid, path: 'f', previous: null });
const blame: Blame = {
  commits: [commit('aaa', 100), commit('bbb', 300), commit('0000000000', 500)],
  lines: [0, 0, 1, 0, 2].map((commit, i) => ({ commit, originalLine: i + 1, text: `${i}` })),
};

describe('blame', () => {
  it('marks where runs start', () => {
    expect(runStarts(blame)).toEqual([true, false, true, true, true]);
  });
  it('rates commit age within the file', () => {
    expect(ages(blame)).toEqual([0, 1, 1]);
    expect(ages({ commits: [commit('aaa', 5)], lines: [] })).toEqual([1]);
  });
});
