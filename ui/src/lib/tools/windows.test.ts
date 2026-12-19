import { describe, expect, it } from 'vitest';
import { toolParams } from './windows';

const q = (p: unknown) => `?${new URLSearchParams({ view: 'tool', params: JSON.stringify(p) })}`;

describe('toolParams', () => {
  it('reads each tool', () => {
    expect(toolParams(q({ tool: 'blame', repoId: 1, path: 'a b.rs', rev: null }))).toEqual({
      tool: 'blame',
      repoId: 1,
      path: 'a b.rs',
      rev: null,
    });
    expect(toolParams(q({ tool: 'history', repoId: 2, path: 'x' }))).toMatchObject({ tool: 'history', path: 'x' });
    expect(toolParams(q({ tool: 'merge', repoId: 2, path: 'x' }))).toMatchObject({ tool: 'merge' });
  });
  it('is null for anything else', () => {
    expect(toolParams('')).toBeNull();
    expect(toolParams('?view=diff')).toBeNull();
    expect(toolParams(q({ tool: 'nope', repoId: 1, path: 'x' }))).toBeNull();
    expect(toolParams(q({ tool: 'blame', repoId: '1', path: 'x' }))).toBeNull();
    expect(toolParams('?view=tool&params=%7B')).toBeNull();
  });
});
