// Workspaces: named sets of open tabs. The button at the foot of the sidebar opens this
// menu; it is also in the toolbar's More menu.
import { confirmAction } from '../ui/confirm';
import { form } from '../ui/form.svelte';
import { popup, type MenuEntry } from '../ui/menu';
import { workspace } from '../workspace.svelte';

const nameField = (value = '') => ({ kind: 'text' as const, key: 'name', label: 'Name', value, required: true, placeholder: 'Work, Side projects…' });

export async function newWorkspace() {
  const v = await form({
    title: 'New Workspace',
    message: 'A workspace keeps its own set of open tabs. The repository list is shared.',
    ok: 'Create and Switch',
    fields: [nameField()],
    validate: (x) => (workspace.workspaces.some((w) => w.name.toLowerCase() === String(x.name).trim().toLowerCase()) ? 'There is already a workspace with that name.' : null),
  });
  if (v) await workspace.createWorkspace(String(v.name).trim());
}

export async function renameWorkspace(id = workspace.current) {
  const w = workspace.workspaces.find((x) => x.id === id);
  if (!w) return;
  const v = await form({ title: 'Rename Workspace', ok: 'Rename', fields: [nameField(w.name)] });
  if (v) await workspace.renameWorkspace(id, String(v.name).trim());
}

export async function deleteWorkspace(id = workspace.current) {
  const w = workspace.workspaces.find((x) => x.id === id);
  if (!w || workspace.workspaces.length < 2) return;
  const ok = await confirmAction(
    `Delete the workspace “${w.name}”? Its tabs are forgotten; the repositories stay on disk and in the list.${id === workspace.current ? ' Headspace switches to another workspace.' : ''}`,
    'Delete',
  );
  if (ok) await workspace.deleteWorkspace(id);
}

export function workspaceEntries(): MenuEntry[] {
  const list = [...workspace.workspaces].sort((a, b) => a.name.localeCompare(b.name, undefined, { sensitivity: 'base', numeric: true }));
  return [
    ...list.map((w) => ({ label: w.name, checked: w.id === workspace.current, action: () => void workspace.switchWorkspace(w.id) })),
    'separator',
    { label: 'New Workspace…', action: () => void newWorkspace() },
    { label: `Rename “${workspace.currentName}”…`, action: () => void renameWorkspace() },
    { label: `Delete “${workspace.currentName}”…`, enabled: workspace.workspaces.length > 1, action: () => void deleteWorkspace() },
  ];
}

export function workspaceMenu(at: { x: number; y: number }) {
  void popup(workspaceEntries(), at);
}
