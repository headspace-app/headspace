import { describe, expect, it } from 'vitest';
import { buildTree, folderPaths } from './tree';

const names = (nodes: { name: string }[]) => nodes.map((n) => n.name);

describe('buildTree', () => {
  it('groups by folder, folders first', () => {
    const t = buildTree(['main', 'feature/login', 'feature/ui/menu', 'dev'], (s) => s);
    expect(names(t)).toEqual(['feature', 'main', 'dev']);
    const feature = t[0];
    expect(feature.kind === 'folder' && names(feature.children)).toEqual(['ui', 'login']);
    expect(folderPaths(t)).toEqual(['feature', 'feature/ui']);
  });

  it('sorts folders and items together by name when asked', () => {
    const t = buildTree(['main', 'Feature/ui/menu', 'feature/login', 'release-10', 'release-9', 'dev', 'zeta/x'], (s) => s, false, true);
    expect(names(t)).toEqual(['dev', 'Feature', 'feature', 'main', 'release-9', 'release-10', 'zeta']);
    const feature = t[2];
    expect(feature.kind === 'folder' && names(feature.children)).toEqual(['login']);
  });

  it('compacts single-child folder chains', () => {
    const t = buildTree(['lib/ClangImporter/a.cpp', 'lib/ClangImporter/b.h', 'README'], (s) => s, true);
    expect(names(t)).toEqual(['lib/ClangImporter', 'README']);
    const f = t[0];
    expect(f.kind === 'folder' && f.path).toBe('lib/ClangImporter');
  });

  it('keeps leaves with their full path', () => {
    const t = buildTree([{ p: 'a/b.txt' }], (x) => x.p);
    const a = t[0];
    expect(a.kind === 'folder' && a.children[0]).toMatchObject({ kind: 'leaf', name: 'b.txt', path: 'a/b.txt' });
  });
});
