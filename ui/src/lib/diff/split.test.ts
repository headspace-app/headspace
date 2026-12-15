import { describe, expect, it } from 'vitest';
import type { DiffLine, Hunk } from '../ipc';
import { segments, splitRows } from './split';

const line = (kind: DiffLine['kind'], text: string): DiffLine => ({
  kind,
  text,
  old: null,
  new: null,
  changes: [],
  noNewline: false,
});

describe('splitRows', () => {
  it('pairs deletions with the additions after them', () => {
    const hunk: Hunk = {
      header: '@@ -1,4 +1,4 @@',
      oldStart: 1,
      oldLines: 4,
      newStart: 1,
      newLines: 4,
      lines: [
        line('context', 'a'),
        line('deleted', 'b'),
        line('deleted', 'c'),
        line('added', 'B'),
        line('context', 'd'),
        line('added', 'e'),
      ],
    };
    const rows = splitRows([hunk]);
    const text = rows.map((r) => (r.kind === 'hunk' ? 'H' : `${r.left?.text ?? '-'}|${r.right?.text ?? '-'}`));
    expect(text).toEqual(['H', 'a|a', 'b|B', 'c|-', 'd|d', '-|e']);
  });
});

describe('segments', () => {
  it('marks changed ranges', () => {
    expect(segments('find(buffer);', [[5, 11]])).toEqual([
      { text: 'find(', changed: false },
      { text: 'buffer', changed: true },
      { text: ');', changed: false },
    ]);
  });
  it('handles no changes and empty text', () => {
    expect(segments('abc', [])).toEqual([{ text: 'abc', changed: false }]);
    expect(segments('', [])).toEqual([{ text: '', changed: false }]);
  });
});
