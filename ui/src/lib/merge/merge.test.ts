import { describe, expect, it } from 'vitest';
import { conflictsOf, contextRows, emptyPick, isResolved, keptLines, parseConflicts, pickSide, resolveConflicts, resultLines } from './merge';

const file = [
  'top\n',
  '<<<<<<< HEAD\n',
  'ours 1\n',
  'ours 2\n',
  '=======\n',
  'theirs\n',
  '>>>>>>> topic\n',
  'middle\r\n',
  '<<<<<<< HEAD\n',
  'a\n',
  '||||||| base\n',
  'o\n',
  '=======\n',
  'b\n',
  '>>>>>>> topic\n',
  'end',
].join('');

describe('conflict resolver', () => {
  const segments = parseConflicts(file);
  const [first, second] = conflictsOf(segments);

  it('splits text and conflicts into lines', () => {
    expect(segments.map((s) => s.kind)).toEqual(['text', 'conflict', 'text', 'conflict', 'text']);
    expect([first.ours, first.theirs, first.oursLabel, first.theirsLabel]).toEqual([['ours 1\n', 'ours 2\n'], ['theirs\n'], 'HEAD', 'topic']);
    expect(second.base).toEqual(['o\n']);
  });

  it('keeps picked lines, ours first unless swapped', () => {
    const p = emptyPick(first);
    expect(isResolved(p)).toBe(false);
    p.ours[1] = true;
    p.theirs[0] = true;
    expect(keptLines(first, p).map((l) => l.text)).toEqual(['ours 2\n', 'theirs\n']);
    p.theirsFirst = true;
    expect(keptLines(first, p).map((l) => l.side)).toEqual(['theirs', 'ours']);
  });

  it('rebuilds the file, keeping line endings', () => {
    expect(resolveConflicts(segments, [pickSide(first, 'ours'), pickSide(second, 'theirs')])).toBe('top\nours 1\nours 2\nmiddle\r\nb\nend');
    expect(resolveConflicts(segments, [pickSide(first, 'ours'), emptyPick(second)])).toBeNull();
    const neither = { ...emptyPick(second), neither: true };
    expect(resolveConflicts(segments, [pickSide(first, 'theirs'), neither])).toBe('top\ntheirs\nmiddle\r\nend');
  });

  it('marks unresolved conflicts in the result', () => {
    const lines = resultLines(segments, [pickSide(first, 'theirs'), emptyPick(second)]);
    expect(lines).toContainEqual({ unresolved: 1 });
    expect(lines).toContainEqual({ text: 'theirs\n', side: 'theirs' });
  });

  it('adds a line ending between lines that lack one, in the file\'s style', () => {
    const c = { kind: 'conflict' as const, ours: ['x'], base: null, theirs: ['y\r\n'], oursLabel: '', theirsLabel: '' };
    const pick = { ours: [true], theirs: [true], theirsFirst: false, neither: false };
    expect(resolveConflicts([c], [pick])).toBe('x\r\ny\r\n');
    expect(resolveConflicts([c], [{ ...pick, theirsFirst: true }])).toBe('y\r\nx');
  });

  it('leaves an unfinished conflict as text', () => {
    expect(parseConflicts('a\n<<<<<<< HEAD\nb\n')).toEqual([{ kind: 'text', lines: ['a\n', '<<<<<<< HEAD\n', 'b\n'] }]);
    expect(parseConflicts('')).toEqual([]);
  });

  it('shortens long unchanged runs around conflicts', () => {
    const ten = Array.from({ length: 10 }, (_, i) => `${i}\n`);
    expect(contextRows(ten, true, true)).toEqual([
      { line: '0\n', number: 0 },
      { line: '1\n', number: 1 },
      { line: '2\n', number: 2 },
      { gap: 4 },
      { line: '7\n', number: 7 },
      { line: '8\n', number: 8 },
      { line: '9\n', number: 9 },
    ]);
    expect(contextRows(ten, false, true)[0]).toEqual({ line: '0\n', number: 0 });
    expect(contextRows(ten, true, false)).toHaveLength(4);
    expect(contextRows(ten.slice(0, 5), true, true)).toHaveLength(5);
  });
});
