import { describe, expect, it } from 'vitest';
import type { Operation } from '../ipc';
import { describeOperation, hasConflictMarkers, markConflicts, sideLabels } from './operation';

const merge: Operation = { state: 'merge', ours: 'main', theirs: 'feature', message: null, step: null, editing: false };
const rebase: Operation = { state: 'rebase', ours: 'main', theirs: 'feature', message: null, step: [2, 5], editing: false };

describe('operation', () => {
  it('describes merges and rebases', () => {
    expect(describeOperation(merge, 2)).toEqual({
      title: 'Merging “feature” into “main”',
      detail: '2 conflicted files to resolve.',
      abort: 'Abort Merge',
    });
    expect(describeOperation(merge, 0).detail).toMatch(/Commit to finish/);
    expect(describeOperation(rebase, 1).title).toBe('Rebasing “feature” onto “main” (commit 2 of 5)');
    expect(describeOperation({ ...rebase, editing: true }, 0)).toMatchObject({
      title: 'Rebasing “feature”: stopped to edit (commit 2 of 5)',
      detail: expect.stringMatching(/stage them and Continue/),
    });
  });
  it('labels sides the way the operation means them', () => {
    expect(sideLabels(merge)).toEqual({ ours: 'Current: main', theirs: 'Incoming: feature' });
    expect(sideLabels(rebase).theirs).toBe('Your commit: feature');
  });
  it('marks conflict regions', () => {
    const text = 'a\n<<<<<<< HEAD\nours\n||||||| base\nold\n=======\ntheirs\n>>>>>>> feature\nz';
    expect(markConflicts(text).map((l) => l.region)).toEqual(['plain', 'marker', 'ours', 'marker', 'base', 'marker', 'theirs', 'marker', 'plain']);
    expect(hasConflictMarkers(text)).toBe(true);
    expect(hasConflictMarkers('a\n=======\nb')).toBe(false);
  });
});
