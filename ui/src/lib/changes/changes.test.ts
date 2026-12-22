import { describe, expect, it } from 'vitest';
import type { StatusFile } from '../ipc';
import { discardMessage, ignorePatterns, pickAfterChange } from './changes';

const f = (path: string, status: StatusFile['status'] = 'modified'): StatusFile => ({ path, oldPath: null, status });

describe('pickAfterChange', () => {
  it('keeps a file that is still listed', () => {
    expect(pickAfterChange({ path: 'b', staged: false }, [f('a'), f('b')], [])).toEqual({ path: 'b', staged: false });
  });
  it('follows a file to the other list', () => {
    expect(pickAfterChange({ path: 'b', staged: false }, [f('a')], [f('b')])).toEqual({ path: 'b', staged: true });
  });
  it('falls back to the same list, then the other', () => {
    expect(pickAfterChange({ path: 'x', staged: true }, [f('a')], [f('c')])).toEqual({ path: 'c', staged: true });
    expect(pickAfterChange({ path: 'x', staged: true }, [f('a')], [])).toEqual({ path: 'a', staged: false });
    expect(pickAfterChange(null, [], [])).toBeNull();
  });
});

describe('ignorePatterns', () => {
  it('offers the file, its extension and its folder', () => {
    expect(ignorePatterns('build/out.log')).toEqual(['/build/out.log', '*.log', '/build/']);
    expect(ignorePatterns('.env')).toEqual(['/.env']);
    // Glob characters match only themselves.
    expect(ignorePatterns('app/[id]/file*.txt')).toEqual(['/app/\\[id\\]/file\\*.txt', '*.txt', '/app/\\[id\\]/']);
  });
});

describe('discardMessage', () => {
  it('warns about deleting untracked files', () => {
    expect(discardMessage([f('a.txt')])).toBe('Discard changes to “a.txt”? This can\'t be undone.');
    expect(discardMessage([f('a'), f('n', 'untracked')])).toContain('1 untracked file is deleted');
    expect(discardMessage([f('n', 'untracked')])).toContain('Untracked files are deleted');
  });
});
