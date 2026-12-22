// Folder trees from slash-separated names: branches (`feature/login`) and file paths.

export interface TreeFolder<T> {
  kind: 'folder';
  name: string;
  /** Full path of the folder, e.g. `feature` or `src/lib`. */
  path: string;
  children: TreeNode<T>[];
}

export interface TreeLeaf<T> {
  kind: 'leaf';
  name: string;
  path: string;
  item: T;
}

export type TreeNode<T> = TreeFolder<T> | TreeLeaf<T>;

/**
 * Build a tree; folders come before leaves, each group in input order (callers sort).
 * With `compact`, single-child folder chains merge (`src/lib` instead of `src` › `lib`).
 */
/** Sorts names the way people read them: case ignored, `v2` before `v10`. */
export const byName = (a: string, b: string) => a.localeCompare(b, undefined, { numeric: true, sensitivity: 'base' }) || (a < b ? -1 : a > b ? 1 : 0);

/**
 * Folders first, each group in the items' order; with `alphabetical`, folders and items
 * together by name at every level (branches: `develop`, `feature/`, `main`).
 */
export function buildTree<T>(items: T[], pathOf: (item: T) => string, compact = false, alphabetical = false): TreeNode<T>[] {
  const root: TreeFolder<T> = { kind: 'folder', name: '', path: '', children: [] };
  // Folders by path: tens of thousands of files stay fast.
  const folders = new Map<string, TreeFolder<T>>();
  for (const item of items) {
    const parts = pathOf(item).split('/');
    let folder = root;
    let path = '';
    for (let i = 0; i < parts.length - 1; i++) {
      path = i === 0 ? parts[0] : `${path}/${parts[i]}`;
      let next = folders.get(path);
      if (!next) {
        next = { kind: 'folder', name: parts[i], path, children: [] };
        folders.set(path, next);
        folder.children.push(next);
      }
      folder = next;
    }
    folder.children.push({ kind: 'leaf', name: parts[parts.length - 1], path: pathOf(item), item });
  }
  const finish = (nodes: TreeNode<T>[]): TreeNode<T>[] => {
    const out = nodes.map((n) => {
      if (n.kind === 'leaf') return n;
      let f: TreeFolder<T> = { ...n, children: finish(n.children) };
      while (compact && f.children.length === 1 && f.children[0].kind === 'folder') {
        const only: TreeFolder<T> = f.children[0];
        f = { ...only, name: `${f.name}/${only.name}` };
      }
      return f;
    });
    if (alphabetical) return out.sort((a, b) => byName(a.name, b.name));
    return [...out.filter((n) => n.kind === 'folder'), ...out.filter((n) => n.kind === 'leaf')];
  };
  return finish(root.children);
}

/** Every folder path in a tree (to expand all). */
export function folderPaths<T>(nodes: TreeNode<T>[]): string[] {
  return nodes.flatMap((n) => (n.kind === 'folder' ? [n.path, ...folderPaths(n.children)] : []));
}
