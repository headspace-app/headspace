// Which sidebar sections are open, remembered between launches. Branches start open, the
// others closed.
import { SvelteSet } from 'svelte/reactivity';

const KEY = 'headspace.sidebarSections';
const DEFAULT = ['branches'];

function load(): string[] {
  try {
    const v: unknown = JSON.parse(localStorage.getItem(KEY) ?? 'null');
    return Array.isArray(v) ? v.filter((x) => typeof x === 'string') : DEFAULT;
  } catch {
    return DEFAULT;
  }
}

const open = new SvelteSet<string>(typeof localStorage === 'undefined' ? DEFAULT : load());

export const sectionOpen = (key: string) => open.has(key);

export function toggleSection(key: string) {
  if (!open.delete(key)) open.add(key);
  localStorage.setItem(KEY, JSON.stringify([...open]));
}
