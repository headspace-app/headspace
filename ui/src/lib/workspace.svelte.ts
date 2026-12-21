// Opening, closing and restoring repository tabs, the recent list, and the Repository
// Manager's folders of repositories.
import * as ipc from './ipc';
import type { Library } from './ipc';
import { emptyLibrary } from './manager/library';
import { RepoTab } from './repo/repo.svelte';
import { tabs } from './tabs.svelte';

class Workspace {
  recent = $state<string[]>([]);
  library = $state<Library>(emptyLibrary());
  /** The repository whose summary the Repository Manager shows; null shows the welcome. */
  selected = $state<string | null>(null);
  /** Shown above the content until dismissed (failed opens and the like). */
  message = $state<string | null>(null);

  async openRepository(path: string): Promise<boolean> {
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
      tabs.addRepo(repo);
      this.persist();
      void ipc.stateGet().then((s) => (this.recent = s.recent));
      await repo.load();
      return true;
    } catch (e) {
      this.message = String(e);
      return false;
    }
  }

  closeTab(id: number) {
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
    const paths = state?.open_tabs ?? [];
    for (const p of paths) {
      tabs.openManager();
      if (!(await this.openRepository(p))) tabs.close(tabs.activeId!);
    }
    if (tabs.list.length === 0) tabs.openManager();
    const active = state?.active_tab;
    const repoTabs = tabs.list.filter((t) => t.kind === 'repo');
    if (active !== null && active !== undefined && repoTabs[active]) tabs.activate(repoTabs[active].id);
    // Failed reopenings are not worth a message on launch.
    this.message = null;
    this.persist();
  }

  persist() {
    const repoTabs = tabs.list.flatMap((t) => (t.kind === 'repo' ? [t] : []));
    const active = repoTabs.findIndex((t) => t.id === tabs.activeId);
    void ipc
      .stateSaveTabs(
        repoTabs.map((t) => t.repo.info.path),
        active >= 0 ? active : null,
      )
      .catch((e) => console.error('could not save tabs', e));
  }

  onRepoChanged(e: ipc.RepoChanged) {
    const repo = tabs.repos.find((r) => r.id === e.id);
    if (repo) void repo.refresh(e);
  }
}

export const workspace = new Workspace();
