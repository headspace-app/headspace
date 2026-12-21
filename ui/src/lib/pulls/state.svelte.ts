// The Pull Requests view's state for each repository tab, kept while the tab is open so
// switching views doesn't reload the list.
import * as ipc from '../ipc';
import type { HostedRemote, PullState, PullSummary, PullView } from '../ipc';
import type { RepoTab } from '../repo/repo.svelte';

/** The page size of the list (see headspace-hosting). */
const PAGE = 50;

export class PullsState {
  remote = $state<string | null>(null);
  state = $state<PullState>('open');
  filter = $state('');
  list = $state<PullSummary[]>([]);
  page = $state(0);
  more = $state(false);
  loading = $state(false);
  error = $state<string | null>(null);
  selected = $state<number | null>(null);
  view = $state<PullView | null>(null);
  viewError = $state<string | null>(null);
  viewLoading = $state(false);
  tab = $state<'overview' | 'commits' | 'files'>('overview');
  file = $state<string | null>(null);
  #generation = 0;
  #viewGeneration = 0;

  constructor(private repo: RepoTab) {}

  get hosted(): HostedRemote | null {
    const all = this.repo.hosted.filter((r) => r.service);
    return all.find((r) => r.remote === this.remote) ?? all[0] ?? null;
  }

  async load(more = false) {
    const remote = this.hosted;
    if (!remote) return;
    const gen = ++this.#generation;
    this.loading = true;
    this.error = null;
    const page = more ? this.page + 1 : 1;
    try {
      const items = await ipc.repoPullRequests(this.repo.id, remote.remote, this.state, page);
      if (gen !== this.#generation) return;
      this.list = more ? [...this.list, ...items.filter((p) => !this.list.some((q) => q.number === p.number))] : items;
      this.page = page;
      this.more = items.length === PAGE;
    } catch (e) {
      if (gen === this.#generation) this.error = String(e);
    } finally {
      if (gen === this.#generation) this.loading = false;
    }
  }

  async select(number: number | null) {
    this.selected = number;
    this.view = null;
    this.viewError = null;
    this.file = null;
    const remote = this.hosted;
    if (number === null || !remote) return;
    const gen = ++this.#viewGeneration;
    this.viewLoading = true;
    try {
      const v = await ipc.repoPullRequest(this.repo.id, remote.remote, number);
      if (gen !== this.#viewGeneration) return;
      this.view = v;
      this.file = v.files[0]?.path ?? null;
    } catch (e) {
      if (gen === this.#viewGeneration) this.viewError = String(e);
    } finally {
      if (gen === this.#viewGeneration) this.viewLoading = false;
    }
  }

  /** Read the selected pull request again (after merging, commenting…), keeping the tab
   *  and file; the list too. */
  async refresh() {
    const remote = this.hosted;
    const number = this.selected;
    void this.load();
    if (number === null || !remote) return;
    const gen = ++this.#viewGeneration;
    try {
      const v = await ipc.repoPullRequest(this.repo.id, remote.remote, number);
      if (gen !== this.#viewGeneration) return;
      this.view = v;
      if (!v.files.some((f) => f.path === this.file)) this.file = v.files[0]?.path ?? null;
    } catch (e) {
      if (gen === this.#viewGeneration) this.viewError = String(e);
    }
    void this.repo.loadBranchPulls();
  }

  /** The list, filtered by title, number, author, branch or label. */
  get shown(): PullSummary[] {
    const q = this.filter.trim().toLowerCase().replace(/^#/, '');
    if (!q) return this.list;
    return this.list.filter(
      (p) =>
        String(p.number).startsWith(q) ||
        p.title.toLowerCase().includes(q) ||
        p.author.toLowerCase().includes(q) ||
        p.headRef.toLowerCase().includes(q) ||
        p.labels.some((l) => l.toLowerCase().includes(q)),
    );
  }
}

const states = new WeakMap<RepoTab, PullsState>();

export function pullsOf(repo: RepoTab): PullsState {
  let s = states.get(repo);
  if (!s) states.set(repo, (s = new PullsState(repo)));
  return s;
}
