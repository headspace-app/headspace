import { describe, expect, it } from 'vitest';
import { addFolder, addRepos, emptyLibrary, folderPath, moveFolder, moveRepo, removeFolder, removeRepo, renameFolder, tree } from './library';

describe('library', () => {
  it('builds folders and a sorted tree', () => {
    let { library: lib, id: work } = addFolder(emptyLibrary(), ' Work ', null);
    const r = addFolder(lib, 'Client', work);
    lib = r.library;
    lib = addRepos(lib, ['/code/zeta', '/code/alpha', '/code/alpha'], null);
    lib = addRepos(lib, ['/code/b2', '/code/b10'], r.id);
    expect(lib.repos).toHaveLength(4);
    const t = tree(lib);
    expect(t.repos.map((x) => x.path)).toEqual(['/code/alpha', '/code/zeta']);
    expect(t.folders[0].folder.name).toBe('Work');
    expect(t.folders[0].folders[0].repos.map((x) => x.path)).toEqual(['/code/b2', '/code/b10']);
    expect(folderPath(lib, r.id)).toBe('Work / Client');
    expect(folderPath(renameFolder(lib, work, 'Job'), r.id)).toBe('Job / Client');
  });

  it('moves and removes', () => {
    let { library: lib, id: a } = addFolder(emptyLibrary(), 'A', null);
    const b = addFolder(lib, 'B', a);
    lib = addRepos(b.library, ['/x'], b.id);
    lib = moveRepo(lib, '/x', a);
    expect(lib.repos[0].folder).toBe(a);
    // Not into itself or its own subfolder.
    expect(moveFolder(lib, a, b.id)).toBe(lib);
    expect(moveFolder(lib, b.id, null).folders.find((f) => f.id === b.id)?.parent).toBeNull();
    // Removing A moves B and /x to the top.
    const removed = removeFolder(lib, a);
    expect(removed.folders).toEqual([{ id: b.id, name: 'B', parent: null }]);
    expect(removed.repos[0].folder).toBeNull();
    expect(removeRepo(removed, '/x').repos).toEqual([]);
  });

  it('survives broken data', () => {
    const lib = { folders: [{ id: 1, name: 'Loop', parent: 1 }], repos: [{ path: '/y', folder: 9 }] };
    const t = tree(lib);
    expect(t.repos).toHaveLength(1);
    expect(folderPath(lib, 1)).toBe('Loop');
  });
});
