// Blame display helpers: which lines start a new run of the same commit, and how old each
// commit is relative to the file's oldest and newest (for the age bar).
import type { Blame } from '../ipc';

export const UNCOMMITTED = /^0+$/;

/** For each line: whether it starts a run of lines from the same commit. */
export function runStarts(blame: Blame): boolean[] {
  return blame.lines.map((l, i) => i === 0 || blame.lines[i - 1].commit !== l.commit);
}

/** 0 for the oldest commit in the file, 1 for the newest (and uncommitted lines). */
export function ages(blame: Blame): number[] {
  const times = blame.commits.filter((c) => !UNCOMMITTED.test(c.oid)).map((c) => c.time);
  const min = Math.min(...times);
  const max = Math.max(...times);
  return blame.commits.map((c) => (UNCOMMITTED.test(c.oid) || max === min ? 1 : (c.time - min) / (max - min)));
}
