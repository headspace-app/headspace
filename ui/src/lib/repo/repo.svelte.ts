// One open repository: its info, refs, change count and the commit list, which Rust keeps
// and we read in pages as the list scrolls.
import { SvelteMap } from 'svelte/reactivity';
import * as ipc from '../ipc';
import type { CommitDetails, HistoryRow, Refs, RepoId, RepoInfo } from '../ipc';

export const PAGE_SIZE = 200;

export type RepoView = 'commits' | 'changes';

export class RepoTab {
  readonly id: RepoId;
  info = $state<RepoInfo>()!;
  refs = $state<Refs | null>(null);
  changeCount = $state(0);
  /** Rows in the commit list. */
  count = $state(0);
  /** Widest graph row in lanes. */
  maxWidth = $state(1);
  historyLoaded = $state(false);
  view = $state<RepoView>('commits');
  selectedIndex = $state<number | null>(null);
  selectedOid = $state<string | null>(null);
  details = $state<CommitDetails | null>(null);
  detailsError = $state<string | null>(null);
  error = $state<string | null>(null);
  /** Incremented to ask the commit list to scroll the selection into view. */
  revealRequest = $state(0);

  #pages = new SvelteMap<number, HistoryRow[]>();
  #loading = new Set<number>();
  /** Bumped on every reload so late page responses for old data are dropped. */
  #generation = 0;
  #detailsFor: string | null = null;

  constructor(id: RepoId, info: RepoInfo) {
    this.id = id;
    this.info = info;
  }

  get title(): string {
    return this.info.name + (this.changeCount > 0 ? '*' : '');
  }

  async load() {
    await Promise.all([this.loadRefs(), this.loadChangeCount(), this.loadHistory(false)]);
    if (this.selectedIndex === null && this.count > 0) await this.selectHead();
  }

  async loadRefs() {
    try {
      this.refs = await ipc.repoRefs(this.id);
    } catch (e) {
      this.error = `Could not read branches: ${e}`;
    }
  }

  async loadChangeCount() {
    this.changeCount = await ipc.repoChangeCount(this.id).catch(() => this.changeCount);
  }

  async loadHistory(reload: boolean) {
    try {
      const h = await ipc.repoHistory(this.id, reload);
      this.#generation++;
      this.#pages.clear();
      this.#loading.clear();
      this.count = h.count;
      this.maxWidth = Math.max(1, h.maxWidth);
      this.historyLoaded = true;
    } catch (e) {
      this.error = `Could not read history: ${e}`;
    }
  }

  /** Called when the file watcher reports a change. */
  async refresh(change: { refs: boolean; files: boolean }) {
    if (change.refs) {
      const selected = this.selectedOid;
      this.info = await ipc.repoInfo(this.id).catch(() => this.info);
      await Promise.all([this.loadRefs(), this.loadHistory(true)]);
      // Keep the same commit selected if it still exists.
      const index = selected ? await ipc.repoFindCommit(this.id, selected).catch(() => null) : null;
      if (index !== null) this.selectedIndex = index;
      else if (this.count > 0) await this.selectHead();
      else this.clearSelection();
    }
    if (change.files) await this.loadChangeCount();
  }

  /** A row if its page is loaded; requests the page otherwise. */
  row(index: number): HistoryRow | undefined {
    const page = Math.floor(index / PAGE_SIZE);
    const rows = this.#pages.get(page);
    if (rows) return rows[index - page * PAGE_SIZE];
    void this.#loadPage(page);
    return undefined;
  }

  async #loadPage(page: number) {
    if (this.#loading.has(page)) return;
    this.#loading.add(page);
    const generation = this.#generation;
    try {
      const rows = await ipc.repoHistoryPage(this.id, page * PAGE_SIZE, PAGE_SIZE);
      if (generation === this.#generation) this.#pages.set(page, rows);
    } catch (e) {
      if (generation === this.#generation) this.error = `Could not read history: ${e}`;
    } finally {
      if (generation === this.#generation) this.#loading.delete(page);
    }
  }

  async rowAsync(index: number): Promise<HistoryRow | undefined> {
    const page = Math.floor(index / PAGE_SIZE);
    if (!this.#pages.has(page)) {
      this.#loading.delete(page);
      await this.#loadPage(page);
    }
    return this.#pages.get(page)?.[index - page * PAGE_SIZE];
  }

  async select(index: number) {
    if (index < 0 || index >= this.count) return;
    this.view = 'commits';
    this.selectedIndex = index;
    const row = await this.rowAsync(index);
    if (!row || this.selectedIndex !== index) return;
    this.selectedOid = row.oid;
    await this.loadDetails(row.oid);
  }

  /** Select a commit by id (branch tips, parents); false if it is not in the list. */
  async selectOid(oid: string): Promise<boolean> {
    const index = await ipc.repoFindCommit(this.id, oid).catch(() => null);
    if (index === null) return false;
    await this.select(index);
    this.revealRequest++;
    return true;
  }

  async selectHead() {
    const oid = this.info.head.oid;
    if (!(oid && (await this.selectOid(oid)))) await this.select(0);
  }

  clearSelection() {
    this.selectedIndex = null;
    this.selectedOid = null;
    this.details = null;
  }

  async loadDetails(oid: string) {
    this.#detailsFor = oid;
    this.detailsError = null;
    try {
      const d = await ipc.repoCommit(this.id, oid);
      if (this.#detailsFor === oid) this.details = d;
    } catch (e) {
      if (this.#detailsFor === oid) {
        this.details = null;
        this.detailsError = String(e);
      }
    }
  }
}
