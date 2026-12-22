// Opening, closing and restoring repository tabs, workspaces (named sets of tabs), the
// recent list, and the Repository Manager's folders of repositories.
import * as ipc from './ipc';
import type { AppState, Library, WorkspaceEntry } from './ipc';
import { emptyLibrary } from './manager/library';
import { RepoTab } from './repo/repo.svelte';
import { tabs } from './tabs.svelte';
import { confirmDanger } from './ui/confirm';

class Workspace {
  recent = $state<string[]>([]);
  library = $state<Library>(emptyLibrary());
  /** The repository whose summary the Repository Manager shows; null shows the welcome. */
  selected = $state<string | null>(null);
  /** Shown above the content until dismissed (failed opens and the like). */
  message = $state<string | null>(null);
  workspaces = $state<WorkspaceEntry[]>([]);
  /** The current workspace's id. */
  current = $state(1);
  /** Tabs are being closed and opened for another workspace. */
  switching = $state(false);

  get currentName(): string {
    return this.workspaces.find((w) => w.id === this.current)?.name ?? 'Default';
  }

  #took(state: AppState) {
    this.workspaces = state.workspaces ?? [];
    this.current = state.workspace ?? 1;
  }

  /** Open a repository in the Repository Manager tab `into` (the active one by default). */
  async openRepository(path: string, into: number | null = tabs.activeId): Promise<boolean> {
    const existing = tabs.findRepo(path);
    if (existing) {
      tabs.activate(existing.id);
      return true;
    }
    try {
      const { id, info, branchPrefs } = await ipc.repoOpen(path);
      // The path may have been a subfolder: check again with the repository's root.
      const again = tabs.findRepo(info.path);
      if (again) {
        void ipc.repoClose(id);
        tabs.activate(again.id);
        return true;
      }
      const repo = new RepoTab(id, info, branchPrefs);
      tabs.addRepo(repo, into);
      this.persist();
      void ipc.stateGet().then((s) => (this.recent = s.recent));
      await repo.load();
      return true;
    } catch (e) {
      this.message = String(e);
      return false;
    }
  }

  /** Close a tab; one whose repository is busy (a push, a rebase) after asking. */
  async closeTab(id: number) {
    const tab = tabs.list.find((t) => t.id === id);
    if (tab?.kind === 'repo' && tab.repo.busy) {
      const ok = await confirmDanger(
        `${tab.repo.title} is still working (${tab.repo.progress ?? 'an operation'}). Close it anyway? A network operation is cancelled; anything else finishes on its own.`,
        'Close',
      );
      if (!ok || !tabs.list.some((t) => t.id === id)) return;
      if (tab.repo.cancellable) await ipc.repoCancel(tab.repo.id).catch(() => {});
    }
    const closed = tabs.close(id);
    if (closed?.kind === 'repo') void ipc.repoClose(closed.repo.id);
    this.persist();
  }

  /** Save the folders and repositories (shown at once, saved in the background). */
  setLibrary(next: Library) {
    this.library = next;
    ipc
      .librarySave(next)
      .then((s) => (this.library = s.library))
      .catch((e) => (this.message = `Could not save the repository list: ${e}`));
  }

  async removeRecent(path: string) {
    this.recent = (await ipc.recentRemove(path)).recent;
  }

  /** Reopen the tabs from last time; a Repository Manager tab if there were none. */
  async restore() {
    const state = await ipc.stateGet().catch(() => null);
    this.recent = state?.recent ?? [];
    this.library = state?.library ?? emptyLibrary();
    if (state) this.#took(state);
    await this.#openTabs(state);
    this.persist();
  }

  /** Open a workspace's tabs (in a window with none). */
  async #openTabs(state: AppState | null) {
    const paths = state?.open_tabs ?? [];
    // All at once, each in its own placeholder tab (so the order stays, whichever finishes
    // first and whichever tab is clicked meanwhile).
    const unique = [...new Set(paths)];
    const placeholders = unique.map(() => tabs.openManager().id);
    this.#opening = true;
    await Promise.all(
      unique.map(async (p, i) => {
        const placeholder = placeholders[i];
        const opened = await this.openRepository(p, placeholder);
        // Failed, or already open: the placeholder goes.
        if (!opened || tabs.list.find((t) => t.id === placeholder)?.kind === 'manager') tabs.close(placeholder);
      }),
    ).finally(() => (this.#opening = false));
    if (tabs.list.length === 0) tabs.openManager();
    const active = state?.active_tab;
    const repoTabs = tabs.list.filter((t) => t.kind === 'repo');
    if (active !== null && active !== undefined && repoTabs[active]) tabs.activate(repoTabs[active].id);
    // Failed reopenings are not worth a message on launch.
    this.message = null;
  }

  /** The repository tabs open now, and which one is active. */
  #tabsNow(): [string[], number | null] {
    const repoTabs = tabs.list.flatMap((t) => (t.kind === 'repo' ? [t] : []));
    const active = repoTabs.findIndex((t) => t.id === tabs.activeId);
    return [repoTabs.map((t) => t.repo.info.path), active >= 0 ? active : null];
  }

  /** Tabs are being reopened: saved once they all are. */
  #opening = false;

  persist() {
    if (this.switching || this.#opening) return;
    void ipc.stateSaveTabs(...this.#tabsNow()).catch((e) => console.error('could not save tabs', e));
  }

  // ---- Workspaces

  async createWorkspace(name: string, switchTo = true) {
    try {
      const state = await ipc.workspaceCreate(name);
      this.#took(state);
      const id = Math.max(...state.workspaces.map((w) => w.id));
      if (switchTo) await this.switchWorkspace(id);
    } catch (e) {
      this.message = String(e);
    }
  }

  async renameWorkspace(id: number, name: string) {
    try {
      this.#took(await ipc.workspaceRename(id, name));
    } catch (e) {
      this.message = String(e);
    }
  }

  /** A reason not to close the tabs now (a long-running operation), or null. */
  #blocked(): string | null {
    const busy = tabs.repos.find((r) => r.busy);
    return busy ? `Wait for ${busy.title} to finish what it is doing before switching workspaces.` : null;
  }

  /** Close this workspace's tabs and open the other one's. */
  async switchWorkspace(id: number) {
    if (id === this.current || this.switching) return;
    const blocked = this.#blocked();
    if (blocked) {
      this.message = blocked;
      return;
    }
    let state: AppState;
    try {
      state = await ipc.workspaceSwitch(id, ...this.#tabsNow());
    } catch (e) {
      this.message = String(e);
      return;
    }
    await this.#replaceTabs(state);
  }

  async deleteWorkspace(id: number) {
    const blocked = id === this.current ? this.#blocked() : null;
    if (blocked) {
      this.message = blocked;
      return;
    }
    try {
      const state = await ipc.workspaceDelete(id, ...this.#tabsNow());
      if (state.workspace !== this.current) await this.#replaceTabs(state);
      else this.#took(state);
    } catch (e) {
      this.message = String(e);
    }
  }

  async #replaceTabs(state: AppState) {
    this.switching = true;
    try {
      this.#took(state);
      for (const r of tabs.repos) void ipc.repoClose(r.id);
      tabs.list.splice(0);
      tabs.activeId = null;
      await this.#openTabs(state);
    } finally {
      this.switching = false;
    }
    this.persist();
  }

  onRepoChanged(e: ipc.RepoChanged) {
    const repo = tabs.repos.find((r) => r.id === e.id);
    if (repo) void repo.refresh(e);
  }
}

export const workspace = new Workspace();
