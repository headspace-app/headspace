import { describe, expect, it } from 'vitest';
import { parsePatch } from './patch';

const file = { path: 'a.rs', oldPath: null, status: 'modified' as const };

describe('parsePatch', () => {
  it('numbers lines through hunks', () => {
    const d = parsePatch('@@ -1,3 +1,3 @@ fn main\n a\n-b\n+B\n c\n@@ -10 +10,2 @@\n x\n+y', file);
    expect(d.binary).toBe(false);
    expect(d.hunks).toHaveLength(2);
    const [h1, h2] = d.hunks;
    expect(h1.header).toBe('@@ -1,3 +1,3 @@ fn main');
    expect(h1.lines.map((l) => [l.kind, l.old, l.new, l.text])).toEqual([
      ['context', 1, 1, 'a'],
      ['deleted', 2, null, 'b'],
      ['added', null, 2, 'B'],
      ['context', 3, 3, 'c'],
    ]);
    expect([h2.oldStart, h2.oldLines, h2.newStart, h2.newLines]).toEqual([10, 1, 10, 2]);
    expect(h2.lines.map((l) => [l.old, l.new])).toEqual([
      [10, 10],
      [null, 11],
    ]);
  });

  it('marks a missing final newline and keeps empty context lines', () => {
    const d = parsePatch('@@ -1,2 +1,2 @@\n \n-old\n\\ No newline at end of file\n+new\n\\ No newline at end of file\n', file);
    const lines = d.hunks[0].lines;
    expect(lines.map((l) => [l.kind, l.text, l.noNewline])).toEqual([
      ['context', '', false],
      ['deleted', 'old', true],
      ['added', 'new', true],
    ]);
  });

  it('treats a missing patch as binary', () => {
    expect(parsePatch(null, file)).toMatchObject({ binary: true, hunks: [] });
    expect(parsePatch('', file).hunks).toEqual([]);
  });
});
