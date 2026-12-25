// Open tabs: Repository Manager tabs and repository tabs.
import type { RepoTab } from './repo/repo.svelte';

export type Tab =
  | { id: number; kind: 'manager' }
  | { id: number; kind: 'repo'; repo: RepoTab };

export const tabTitle = (t: Tab) => (t.kind === 'manager' ? 'Repository Manager' : t.repo.title);

export class Tabs {
  list = $state<Tab[]>([]);
  activeId = $state<number | null>(null);
  #next = 1;

  get active(): Tab | undefined {
    return this.list.find((t) => t.id === this.activeId);
  }

  get repos(): RepoTab[] {
    return this.list.flatMap((t) => (t.kind === 'repo' ? [t.repo] : []));
  }

  openManager(): Tab {
    const tab: Tab = { id: this.#next++, kind: 'manager' };
    this.list.push(tab);
    this.activeId = tab.id;
    return tab;
  }

  /** Show a repository: in place of the Repository Manager tab `into` (the active one by
   *  default), or in a new tab. It becomes active if the tab it replaces was. */
  addRepo(repo: RepoTab, into: number | null = this.activeId): Tab {
    const tab: Tab = { id: this.#next++, kind: 'repo', repo };
    const i = this.list.findIndex((t) => t.id === into);
    const wasActive = into === this.activeId;
    if (i >= 0 && this.list[i].kind === 'manager') this.list[i] = tab;
    else this.list.push(tab);
    if (wasActive || i < 0) this.activeId = tab.id;
    return tab;
  }

  /** Move a tab to position `to` (dragging tabs to reorder them). */
  move(id: number, to: number) {
    const from = this.list.findIndex((t) => t.id === id);
    if (from < 0) return;
    const target = Math.max(0, Math.min(this.list.length - 1, to));
    if (target === from) return;
    const [tab] = this.list.splice(from, 1);
    this.list.splice(target, 0, tab);
  }

  findRepo(path: string): Tab | undefined {
    return this.list.find((t) => t.kind === 'repo' && t.repo.info.path === path);
  }

  activate(id: number) {
    if (this.list.some((t) => t.id === id)) this.activeId = id;
  }

  /** Close a tab and select its neighbor; returns the closed tab. The window keeps one tab. */
  close(id: number): Tab | undefined {
    const i = this.list.findIndex((t) => t.id === id);
    if (i < 0) return undefined;
    const [closed] = this.list.splice(i, 1);
    if (this.list.length === 0) {
      this.openManager();
    } else if (this.activeId === id) {
      this.activeId = this.list[Math.min(i, this.list.length - 1)].id;
    }
    return closed;
  }
}

export const tabs = new Tabs();
