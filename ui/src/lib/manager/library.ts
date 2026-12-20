// The Repository Manager's folders of repositories: pure edits of a Library (saved to
// state.json by the workspace) and the tree the sidebar shows.
import type { Library, LibraryFolder, LibraryRepo } from '../ipc';

export const emptyLibrary = (): Library => ({ folders: [], repos: [] });

export function addFolder(lib: Library, name: string, parent: number | null): { library: Library; id: number } {
  const id = Math.max(0, ...lib.folders.map((f) => f.id)) + 1;
  return { library: { ...lib, folders: [...lib.folders, { id, name: name.trim(), parent }] }, id };
}

export function renameFolder(lib: Library, id: number, name: string): Library {
  return { ...lib, folders: lib.folders.map((f) => (f.id === id ? { ...f, name: name.trim() } : f)) };
}

/** Remove a folder; what was in it moves to its parent. */
export function removeFolder(lib: Library, id: number): Library {
  const parent = lib.folders.find((f) => f.id === id)?.parent ?? null;
  return {
    folders: lib.folders.filter((f) => f.id !== id).map((f) => (f.parent === id ? { ...f, parent } : f)),
    repos: lib.repos.map((r) => (r.folder === id ? { ...r, folder: parent } : r)),
  };
}

/** Add repositories (to `folder`); ones already there stay where they are. */
export function addRepos(lib: Library, paths: string[], folder: number | null): Library {
  const have = new Set(lib.repos.map((r) => r.path));
  const added = [...new Set(paths)].filter((p) => !have.has(p)).map((path) => ({ path, folder }));
  return { ...lib, repos: [...lib.repos, ...added] };
}

export function removeRepo(lib: Library, path: string): Library {
  return { ...lib, repos: lib.repos.filter((r) => r.path !== path) };
}

export function moveRepo(lib: Library, path: string, folder: number | null): Library {
  return { ...lib, repos: lib.repos.map((r) => (r.path === path ? { ...r, folder } : r)) };
}

/** Whether `id` is `ancestor` or inside it. */
function within(lib: Library, id: number | null, ancestor: number): boolean {
  const seen = new Set<number>();
  for (let at = id; at !== null && !seen.has(at); at = lib.folders.find((f) => f.id === at)?.parent ?? null) {
    if (at === ancestor) return true;
    seen.add(at);
  }
  return false;
}

/** Move a folder into another (or the top); refused into itself or its own subfolders. */
export function moveFolder(lib: Library, id: number, parent: number | null): Library {
  if (parent !== null && within(lib, parent, id)) return lib;
  return { ...lib, folders: lib.folders.map((f) => (f.id === id ? { ...f, parent } : f)) };
}

export interface FolderNode {
  folder: LibraryFolder;
  folders: FolderNode[];
  repos: LibraryRepo[];
}

const byName = (a: string, b: string) => a.localeCompare(b, undefined, { sensitivity: 'base', numeric: true });
const base = (p: string) => p.replace(/[\\/]+$/, '').split(/[\\/]/).pop() ?? p;

/** The folders as a tree, and the repositories at the top; sorted by name. */
export function tree(lib: Library): { folders: FolderNode[]; repos: LibraryRepo[] } {
  const node = (f: LibraryFolder, seen: Set<number>): FolderNode => {
    seen.add(f.id);
    return {
      folder: f,
      folders: lib.folders
        .filter((c) => c.parent === f.id && !seen.has(c.id))
        .sort((a, b) => byName(a.name, b.name))
        .map((c) => node(c, seen)),
      repos: lib.repos.filter((r) => r.folder === f.id).sort((a, b) => byName(base(a.path), base(b.path))),
    };
  };
  const ids = new Set(lib.folders.map((f) => f.id));
  const seen = new Set<number>();
  return {
    folders: lib.folders
      .filter((f) => f.parent === null || !ids.has(f.parent))
      .sort((a, b) => byName(a.name, b.name))
      .map((f) => node(f, seen)),
    repos: lib.repos.filter((r) => r.folder === null || !ids.has(r.folder)).sort((a, b) => byName(base(a.path), base(b.path))),
  };
}

/** `Work / Client`: a folder's place, for menus. */
export function folderPath(lib: Library, id: number): string {
  const names: string[] = [];
  const seen = new Set<number>();
  for (let at: number | null = id; at !== null && !seen.has(at); ) {
    seen.add(at);
    const f = lib.folders.find((x) => x.id === at);
    if (!f) break;
    names.unshift(f.name);
    at = f.parent;
  }
  return names.join(' / ');
}
