// Open tabs. Phase 0 has only Repository Manager tabs; repository tabs arrive in phase 1.

export type TabKind = 'manager';

export interface Tab {
  id: number;
  kind: TabKind;
  title: string;
}

export class Tabs {
  list = $state<Tab[]>([]);
  activeId = $state<number | null>(null);
  #next = 1;

  get active(): Tab | undefined {
    return this.list.find((t) => t.id === this.activeId);
  }

  openManager(): Tab {
    const tab: Tab = { id: this.#next++, kind: 'manager', title: 'Repository Manager' };
    this.list.push(tab);
    this.activeId = tab.id;
    return tab;
  }

  activate(id: number) {
    if (this.list.some((t) => t.id === id)) this.activeId = id;
  }

  /** Close a tab and select its neighbor. The window always keeps one tab. */
  close(id: number) {
    const i = this.list.findIndex((t) => t.id === id);
    if (i < 0) return;
    this.list.splice(i, 1);
    if (this.list.length === 0) {
      this.openManager();
    } else if (this.activeId === id) {
      this.activeId = this.list[Math.min(i, this.list.length - 1)].id;
    }
  }
}

export const tabs = new Tabs();
