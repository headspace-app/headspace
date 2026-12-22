// Repository Manager actions: open, add and create repositories, scan a folder for them,
// and the folder and repository menus of its sidebar.
import { open } from '@tauri-apps/plugin-dialog';
import { writeText } from '../clipboard';
import * as ipc from '../ipc';
import type { Library } from '../ipc';
import { confirmAction } from '../ui/confirm';
import { form } from '../ui/form.svelte';
import { popup, type MenuEntry } from '../ui/menu';
import { workspace } from '../workspace.svelte';
import { addFolder, addRepos, folderPath, moveFolder, moveRepo, removeFolder, removeRepo, renameFolder } from './library';

export const baseName = (p: string) => p.replace(/[\\/]+$/, '').split(/[\\/]/).pop() ?? p;

export async function chooseAndOpen() {
  const path = await open({ directory: true, multiple: false, title: 'Open Repository' });
  if (typeof path === 'string') await workspace.openRepository(path);
}

/** Add an existing repository to the list (into `folder`). */
export async function addRepository(folder: number | null = null) {
  const path = await open({ directory: true, multiple: false, title: 'Add Repository' });
  if (typeof path !== 'string') return;
  try {
    const s = await ipc.repoSummary(path);
    workspace.setLibrary(addRepos(workspace.library, [s.path], folder));
    workspace.selected = s.path;
  } catch (e) {
    workspace.message = String(e);
  }
}

/**
 * Folders dropped from the file manager: repositories are added (into `folder`); a folder
 * that isn't one is scanned for repositories, added in a new folder named after it.
 */
export async function addDropped(paths: string[], folder: number | null) {
  const repos: string[] = [];
  const notes: string[] = [];
  for (const p of paths) {
    const s = await ipc.repoSummary(p).catch(() => null);
    if (s) {
      repos.push(s.path);
      continue;
    }
    const found = await ipc.reposScan(p).catch(() => [] as string[]);
    if (!found.length) {
      notes.push(baseName(p));
      continue;
    }
    const { library, id } = addFolder(workspace.library, baseName(p), folder);
    workspace.setLibrary(addRepos(library, found, id));
  }
  if (repos.length) {
    workspace.setLibrary(addRepos(workspace.library, repos, folder));
    workspace.selected = repos[repos.length - 1];
  }
  if (notes.length) workspace.message = `No Git repositories in ${notes.join(', ')}.`;
}

/** A repository's own name and email for commits (its local git config). */
export async function editIdentity(path: string) {
  let id: Awaited<ReturnType<typeof ipc.repoIdentity>>;
  try {
    id = await ipc.repoIdentity(path);
  } catch (e) {
    workspace.message = String(e);
    return;
  }
  const global = id.global.name || id.global.email ? `${id.global.name || '(no name)'} <${id.global.email || 'no email'}>` : 'none set';
  const v = await form({
    title: 'Name and Email',
    message: `Commits in ${baseName(path)} use these. Leave them empty to use the global ones (${global}), set in Preferences → Git.`,
    ok: 'Save',
    fields: [
      { kind: 'text', key: 'name', label: 'Name', value: id.name, placeholder: id.global.name || 'Your Name' },
      { kind: 'text', key: 'email', label: 'Email', value: id.email, placeholder: id.global.email || 'you@example.com' },
    ],
    validate: (x) => (String(x.email ?? '').trim() && !String(x.email).includes('@') ? 'That doesn’t look like an email address.' : null),
  });
  if (!v) return;
  try {
    await ipc.repoSetIdentity(path, String(v.name ?? ''), String(v.email ?? ''));
  } catch (e) {
    workspace.message = `Could not save the name and email: ${e}`;
  }
}

/** Find the repositories in a folder and add them, in a new folder named after it. */
export async function scanFolder(parent: number | null = null) {
  const dir = await open({ directory: true, multiple: false, title: 'Scan Folder for Repositories' });
  if (typeof dir !== 'string') return;
  try {
    const found = await ipc.reposScan(dir);
    if (!found.length) {
      workspace.message = `No Git repositories were found in ${dir}.`;
      return;
    }
    const have = new Set(workspace.library.repos.map((r) => r.path));
    const fresh = found.filter((p) => !have.has(p));
    if (!fresh.length) {
      workspace.message = `The ${found.length} ${found.length === 1 ? 'repository' : 'repositories'} in ${dir} are already in the list.`;
      return;
    }
    const { library, id } = addFolder(workspace.library, baseName(dir), parent);
    workspace.setLibrary(addRepos(library, fresh, id));
  } catch (e) {
    workspace.message = String(e);
  }
}

export async function newFolder(parent: number | null = null) {
  const v = await form({
    title: 'New Folder',
    ok: 'Create',
    fields: [{ kind: 'text', key: 'name', label: 'Name', required: true }],
  });
  if (v) workspace.setLibrary(addFolder(workspace.library, String(v.name), parent).library);
}

/** `git init` in a new (or empty) folder, then add and open it. */
export async function newRepository() {
  const parent = await open({ directory: true, multiple: false, title: 'Choose Where to Create the Repository' });
  if (typeof parent !== 'string') return;
  const v = await form({
    title: 'New Repository',
    message: `In ${parent}`,
    ok: 'Create',
    fields: [{ kind: 'text', key: 'name', label: 'Name', required: true, placeholder: 'my-project' }],
    validate: (x) => (/[\\/]/.test(String(x.name)) || ['.', '..'].includes(String(x.name).trim()) ? 'The name cannot contain slashes.' : null),
  });
  if (!v) return;
  const sep = parent.includes('\\') && !parent.includes('/') ? '\\' : '/';
  const path = `${parent.replace(/[\\/]+$/, '')}${sep}${String(v.name).trim()}`;
  try {
    await ipc.repoInit(path);
    workspace.setLibrary(addRepos(workspace.library, [path], null));
    await workspace.openRepository(path);
  } catch (e) {
    workspace.message = String(e);
  }
}

/** "Move to" choices: the top and every folder (except `skip` and what is inside it). */
function destinations(lib: Library, current: number | null, move: (to: number | null) => void, skip?: number): MenuEntry[] {
  const inside = (id: number) => {
    for (let at: number | null = id, n = 0; at !== null && n < 100; n++) {
      if (at === skip) return true;
      at = lib.folders.find((f) => f.id === at)?.parent ?? null;
    }
    return false;
  };
  const folders = lib.folders
    .filter((f) => skip === undefined || !inside(f.id))
    .map((f) => ({ id: f.id, label: folderPath(lib, f.id) }))
    .sort((a, b) => a.label.localeCompare(b.label));
  return [
    { label: 'Top Level', enabled: current !== null, action: () => move(null) },
    ...(folders.length ? ['separator' as const] : []),
    ...folders.map((f) => ({ label: f.label, enabled: f.id !== current, action: () => move(f.id) })),
  ];
}

export function repoMenu(path: string, inLibrary: boolean) {
  const lib = workspace.library;
  const entry = lib.repos.find((r) => r.path === path);
  void popup([
    { label: 'Open', action: () => void workspace.openRepository(path) },
    'separator',
    ...(inLibrary && entry
      ? [
          { label: 'Move To', items: destinations(lib, entry.folder, (to) => workspace.setLibrary(moveRepo(workspace.library, path, to))) },
          { label: 'Remove from List', action: () => workspace.setLibrary(removeRepo(workspace.library, path)) },
        ]
      : [{ label: 'Add to Repositories', action: () => workspace.setLibrary(addRepos(workspace.library, [path], null)) }]),
    ...(!inLibrary ? [{ label: 'Remove from Recent', action: () => void workspace.removeRecent(path) }] : []),
    'separator',
    { label: 'Name and Email…', action: () => void editIdentity(path) },
    { label: 'Copy Path', action: () => void writeText(path) },
  ]);
}

export function folderMenu(id: number) {
  const lib = workspace.library;
  const f = lib.folders.find((x) => x.id === id);
  if (!f) return;
  void popup([
    { label: 'Add Repository…', action: () => void addRepository(id) },
    { label: 'Scan Folder for Repositories…', action: () => void scanFolder(id) },
    { label: 'New Folder…', action: () => void newFolder(id) },
    'separator',
    {
      label: 'Rename…',
      action: async () => {
        const v = await form({ title: 'Rename Folder', ok: 'Rename', fields: [{ kind: 'text', key: 'name', label: 'Name', value: f.name, required: true }] });
        if (v) workspace.setLibrary(renameFolder(workspace.library, id, String(v.name)));
      },
    },
    { label: 'Move To', items: destinations(lib, f.parent, (to) => workspace.setLibrary(moveFolder(workspace.library, id, to)), id) },
    {
      label: 'Delete Folder…',
      action: async () => {
        const ok = await confirmAction(`Delete the folder “${f.name}”? Its repositories and folders move up a level; nothing is deleted from disk.`, 'Delete');
        if (ok) workspace.setLibrary(removeFolder(workspace.library, id));
      },
    },
  ]);
}

/** The Repositories section's + menu. */
export function addMenu(at: { x: number; y: number }) {
  void popup(
    [
      { label: 'Add Repository…', action: () => void addRepository() },
      { label: 'Scan Folder for Repositories…', action: () => void scanFolder() },
      { label: 'New Folder…', action: () => void newFolder() },
      'separator',
      { label: 'New Repository…', action: () => void newRepository() },
    ],
    at,
  );
}
