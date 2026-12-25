// One open repository: its info, refs, change count and the commit list, which Rust keeps
// and we read in pages as the list scrolls.
import { SvelteMap } from 'svelte/reactivity';
import * as ipc from '../ipc';
import type {
  BranchPrefs,
  CommitDetails,
  HistoryRow,
  HostedRemote,
  PullSummary,
  LineAction,
  LineRef,
  Operation,
  Outcome,
  Refs,
  RepoId,
  RepoInfo,
  WorkingStatus,
} from '../ipc';
import { nextMatch } from '../commits/search';
import { issuesBase } from '../hosting';

export const PAGE_SIZE = 200;
/** Pages of history rows kept loaded (200 × 200 rows). */
const MAX_PAGES = 200;

const toggled = (list: string[], item: string) => (list.includes(item) ? list.filter((x) => x !== item) : [...list, item]);

/** The main area: Local Changes, or one of the tabs above it. */
export type RepoView = 'changes' | 'commits' | 'branches' | 'pulls' | 'tree' | 'contributors';

export class RepoTab {
  readonly id: RepoId;
  info = $state<RepoInfo>()!;
  refs = $state<Refs | null>(null);
  /** Pinned and hidden branches (full ref names), saved in state.json. */
  branchPrefs = $state<BranchPrefs>({ pinned: [], hidden: [] });
  /** Git flow settings; null until git flow is set up here. */
  flow = $state<ipc.FlowConfig | null>(null);
  /** Git LFS: installed version and tracked patterns (read on open and after changes). */
  lfs = $state<ipc.LfsInfo | null>(null);
  /** Files locked on the LFS server; null until read. */
  lfsLocks = $state<ipc.LfsLock[] | null>(null);
  lfsLocksError = $state<string | null>(null);
  /** File names a case-insensitive disk mixes up; null where there are none. */
  caseProblems = $state<ipc.CaseProblems | null>(null);
  #caseCheck: Promise<void> | null = null;
  changeCount = $state(0);
  /** Rows in the commit list. */
  count = $state(0);
  /** Widest graph row in lanes. */
  maxWidth = $state(1);
  historyLoaded = $state(false);
  #view = $state<RepoView>('commits');
  #lastView = $state<Exclude<RepoView, 'changes'>>('commits');
  /** What the content area shows: Local Changes or one of the view tabs. */
  get view(): RepoView {
    return this.#view;
  }
  set view(v: RepoView) {
    this.#view = v;
    if (v !== 'changes') this.#lastView = v;
  }
  /** The view tab last shown (where the sidebar's History item goes back to). */
  get lastView() {
    return this.#lastView;
  }
  /** The commit search: filters the commit list (subject, author name or email, SHA). */
  filter = $state('');
  /** Commit list rows matching `filter`, in list order; null when not filtering. */
  matches = $state<number[] | null>(null);
  /** Set (by ⌘F) to focus the search field; the field clears it once focused, so showing the
   *  view tabs again later doesn't focus it again. */
  searchFocus = $state(false);
  selectedIndex = $state<number | null>(null);
  /**
   * Commits selected together (Cmd/Ctrl-click, Shift-click), by row; empty when one commit
   * is selected. Includes the selected row.
   */
  multi = new SvelteMap<number, HistoryRow>();
  /** The far end of a Shift-selection (the selected commit is the other end). */
  rangeEnd = $state<number | null>(null);
  /** Bumped by every selection the user makes: a reload restores its selection only if
   *  this didn't change meanwhile. */
  #selections = 0;
  #ranges = 0;
  selectedOid = $state<string | null>(null);
  details = $state<CommitDetails | null>(null);
  detailsError = $state<string | null>(null);
  error = $state<string | null>(null);
  /** Incremented to ask the commit list to scroll the selection into view. */
  revealRequest = $state(0);
  status = $state<WorkingStatus>({ unstaged: [], staged: [] });
  /** Incremented on every status load, so open working-copy diffs reload. */
  statusVersion = $state(0);
  /** A failed operation's message, shown until dismissed. */
  notice = $state<string | null>(null);
  /** A git operation is running. */
  busy = $state(false);
  /** What a network operation is doing ("Fetching origin…", then git's progress lines). */
  progress = $state<string | null>(null);
  /** A network operation that can be cancelled is running. */
  cancellable = $state(false);
  /** The merge, rebase, cherry-pick or revert in progress. */
  operation = $state<Operation | null>(null);
  /** A file for the File Tree to select (Quick Launch). */
  revealFile = $state<string | null>(null);
  /** Remotes on a hosting service (or a known host), `origin` first. */
  hosted = $state<HostedRemote[]>([]);
  /** Open pull requests by the branch they come from (`owner/name` + newline + branch). */
  branchPulls = $state<Map<string, { remote: string; pull: PullSummary }>>(new Map());
  #branchPullsAt = 0;
  /** The Pull Requests view: open one at this number when it next shows. */
  pullToShow = $state<{ remote: string; number: number } | null>(null);
  /** The commit message being written. */
  /** `filledFor`: the operation message already put in once (not again after it's cleared). */
  draft = $state({ subject: '', body: '', amend: false, loadedFromHead: false, loadedFromOperation: false, filledFor: null as string | null });

  #pages = new SvelteMap<number, HistoryRow[]>();
  #loading = new Set<number>();
  /** Bumped on every reload so late page responses for old data are dropped. */
  #generation = 0;
  #detailsFor: string | null = null;

  constructor(id: RepoId, info: RepoInfo, branchPrefs?: BranchPrefs) {
    this.id = id;
    this.info = info;
    if (branchPrefs) this.branchPrefs = branchPrefs;
  }

  isPinned = (ref: string) => this.branchPrefs.pinned.includes(ref);
  isHidden = (ref: string) => this.branchPrefs.hidden.includes(ref);

  togglePinned(ref: string) {
    return this.#saveBranchPrefs({ ...this.branchPrefs, pinned: toggled(this.branchPrefs.pinned, ref) }, false);
  }

  /** Hide a branch's commits from the commit list, or show them again. */
  toggleHidden(ref: string) {
    return this.#saveBranchPrefs({ ...this.branchPrefs, hidden: toggled(this.branchPrefs.hidden, ref) }, true);
  }

  /** Keep pins and hidden branches pointing at the branch after a rename. */
  renamedRef(from: string, to: string) {
    const swap = (list: string[]) => list.map((r) => (r === from ? to : r));
    if (this.isPinned(from) || this.isHidden(from))
      return this.#saveBranchPrefs({ pinned: swap(this.branchPrefs.pinned), hidden: swap(this.branchPrefs.hidden) }, false);
  }

  /** Drop a deleted branch's pin and hidden mark. */
  forgetRef(ref: string) {
    if (this.isPinned(ref) || this.isHidden(ref))
      return this.#saveBranchPrefs({ pinned: this.branchPrefs.pinned.filter((r) => r !== ref), hidden: this.branchPrefs.hidden.filter((r) => r !== ref) }, false);
  }

  async #saveBranchPrefs(prefs: BranchPrefs, history: boolean) {
    const before = this.branchPrefs;
    this.branchPrefs = prefs;
    try {
      await ipc.repoSaveBranchPrefs(this.id, prefs);
    } catch (e) {
      this.branchPrefs = before;
      this.notice = String(e);
      return;
    }
    if (history) {
      const selected = this.selectedOid;
      const made = this.#selections;
      await this.loadHistory(true);
      const index = selected ? await ipc.repoFindCommit(this.id, selected).catch(() => null) : null;
      if (index !== null && made === this.#selections) this.selectedIndex = index;
    }
  }

  get title(): string {
    return this.info.name + (this.changeCount > 0 ? '*' : '');
  }

  async load() {
    await Promise.all([this.loadRefs(), this.loadStatus(), this.loadOperation(), this.loadHistory(false), this.loadLfs(), this.loadCaseProblems()]);
    if (this.selectedIndex === null && this.count > 0) await this.selectHead();
  }

  async loadRefs() {
    try {
      this.refs = await ipc.repoRefs(this.id);
    } catch (e) {
      this.error = `Could not read branches: ${e}`;
    }
    this.flow = await ipc.repoFlowConfig(this.id).catch(() => null);
    await this.loadHosted();
  }

  async loadLfs() {
    this.lfs = this.info.bare ? null : await ipc.repoLfsInfo(this.id).catch(() => null);
    this.#autoLocks();
  }

  /** Locks are on the server: read them unasked only where no password is asked (a
   *  signed-in account); otherwise from the Git LFS menu. */
  #autoLocks() {
    if (this.lfs?.version && this.lfs.patterns.length && this.lfsLocks === null && this.hosted.some((h) => h.account)) void this.loadLfsLocks();
  }

  /** The locks on the LFS server; quietly keeps the old list when that fails. */
  async loadLfsLocks(): Promise<boolean> {
    try {
      this.lfsLocks = await ipc.repoLfsLocks(this.id);
      this.lfsLocksError = null;
      return true;
    } catch (e) {
      this.lfsLocksError = String(e);
      return false;
    }
  }

  lockOf(path: string): ipc.LfsLock | undefined {
    return this.lfsLocks?.find((l) => l.path === path);
  }

  /** Which remotes are on GitHub, GitLab or Bitbucket, and the accounts for them (again after
   * signing in). */
  async loadHosted() {
    this.hosted = await ipc.repoHostedRemotes(this.id).catch(() => []);
    void this.loadBranchPulls(false);
    this.#autoLocks();
  }

  /**
   * The open pull requests of the hosted remotes, for the branch list. Refs change often
   * (every fetch): without `force`, at most once a minute.
   */
  async loadBranchPulls(force = true) {
    if (!this.hosted.some((h) => h.service && h.account)) {
      if (this.branchPulls.size) this.branchPulls = new Map();
      return;
    }
    if (!force && Date.now() - this.#branchPullsAt < 60_000) return;
    this.#branchPullsAt = Date.now();
    const found = await ipc.repoBranchPullRequests(this.id).catch(() => null);
    if (!found) return;
    this.branchPulls = new Map(
      found.filter((f) => f.pull.headRepo).map((f) => [`${f.pull.headRepo!.toLowerCase()}\n${f.pull.headRef}`, f]),
    );
  }

  /** The open pull request from a remote branch (`origin/feature`), if any. */
  pullFor(remoteBranch: string | null): { remote: string; pull: PullSummary } | null {
    if (!remoteBranch || !this.branchPulls.size) return null;
    const h = this.hosted
      .filter((x) => remoteBranch.startsWith(`${x.remote}/`))
      .sort((a, b) => b.remote.length - a.remote.length)[0];
    if (!h) return null;
    const branch = remoteBranch.slice(h.remote.length + 1);
    return this.branchPulls.get(`${h.repo.owner}/${h.repo.name}`.toLowerCase() + `\n${branch}`) ?? null;
  }

  /** The web page for `#123` links in commit messages: origin's repository. */
  /** Where `#123` in commit messages points: the first hosted remote's issues. */
  get issuesUrl(): string | null {
    const h = this.hosted[0];
    return h ? issuesBase(h.webUrl, h.service) : null;
  }

  async loadStatus() {
    try {
      const s = await ipc.repoStatus(this.id);
      this.status = s;
      this.changeCount = new Set([...s.unstaged, ...s.staged].map((f) => f.path)).size;
      this.statusVersion++;
    } catch (e) {
      this.error = `Could not read the working copy: ${e}`;
    }
  }

  // ---- Changes (all refresh what they affect and report failures in `notice`)

  /**
   * Run a git operation, then refresh. Failures go to `notice` unless `quiet`, in which case
   * the error is thrown for the caller to handle (e.g. to offer a forced retry).
   */
  async run(op: () => Promise<unknown>, refs = false, quiet = false): Promise<boolean> {
    this.#running++;
    this.busy = true;
    this.notice = null;
    try {
      this.#outcome(await this.#exclusive(op));
      return true;
    } catch (e) {
      if (quiet) throw e;
      this.notice = String(e);
      return false;
    } finally {
      this.busy = --this.#running > 0;
      await this.refresh({ refs, files: true });
    }
  }

  /** Operations asked for and not finished (waiting their turn or running). */
  #running = 0;
  /** The last operation queued: git commands that change the repository run one at a time
   *  (two at once fail on git's lock files), background fetches included. */
  #queue: Promise<unknown> = Promise.resolve();

  #exclusive<T>(op: () => Promise<T>): Promise<T> {
    const next = this.#queue.then(op, op);
    this.#queue = next.catch(() => {});
    return next;
  }

  #fetching = false;

  /** Fetch in the background (signed-in accounts only, nobody asked), unless busy. */
  fetchQuietly() {
    if (this.busy || this.#fetching) return;
    this.#fetching = true;
    void this.#exclusive(() => ipc.repoFetchQuietly(this.id))
      .then(() => this.refresh({ refs: true, files: false }))
      .catch(() => {})
      .finally(() => (this.#fetching = false));
  }

  /** A network operation: shows `label` then git's progress, and can be cancelled. */
  async network(label: string, op: (onProgress: (line: string) => void) => Promise<unknown>): Promise<boolean> {
    if (this.busy) return false;
    this.progress = label;
    this.cancellable = true;
    try {
      return await this.run(() => op((line) => (this.progress = line)), true);
    } finally {
      this.progress = null;
      this.cancellable = false;
    }
  }

  cancel() {
    void ipc.repoCancel(this.id);
  }

  /** Merges, rebases and pulls may stop for conflicts: show them in Local Changes. */
  #outcome(result: unknown) {
    if ((result as Outcome) === 'conflicts') this.view = 'changes';
  }

  #run = (op: () => Promise<unknown>, refs = false) => this.run(op, refs);

  async loadOperation() {
    this.operation = await ipc.repoOperation(this.id).catch(() => null);
  }

  stage = (paths: string[]) => this.#run(() => ipc.repoStage(this.id, paths));
  unstage = (paths: string[]) => this.#run(() => ipc.repoUnstage(this.id, paths));
  discard = (paths: string[]) => this.#run(() => ipc.repoDiscard(this.id, paths));
  applyLines = (path: string, action: LineAction, lines: LineRef[]) =>
    this.#run(() => ipc.repoApplyLines(this.id, path, action, lines));
  commit = (message: string, amend: boolean) => this.#run(() => ipc.repoCreateCommit(this.id, message, amend), true);
  stashSave = (message: string, includeUntracked: boolean, keepIndex: boolean) =>
    this.#run(() => ipc.repoStashSave(this.id, message, includeUntracked, keepIndex), true);
  stashApply = (s: ipc.Stash, pop: boolean) => this.#run(() => ipc.repoStashApply(this.id, s.index, s.oid, pop), true);
  stashDrop = (s: ipc.Stash) => this.#run(() => ipc.repoStashDrop(this.id, s.index, s.oid), true);
  continueOperation = () => this.#run(() => ipc.repoContinue(this.id), true);
  skipCommit = () => this.#run(() => ipc.repoSkip(this.id), true);
  abortOperation = () => this.#run(() => ipc.repoAbort(this.id), true);
  takeSide = (path: string, ours: boolean) => this.#run(() => ipc.repoTakeSide(this.id, path, ours));
  resolveWithFile = (path: string, source: string) => this.#run(() => ipc.repoResolveWithFile(this.id, path, source));
  async keepBoth(path: string) {
    let other = '';
    if (await this.#run(async () => (other = await ipc.repoKeepBoth(this.id, path))))
      this.notice = `Kept both versions: theirs is saved as “${other}”.`;
  }
  mergeTool = (path: string) => this.#run(() => ipc.repoMergeTool(this.id, path));
  ignore = (pattern: string) => this.#run(() => ipc.repoIgnore(this.id, pattern));

  /** Show a commit that is not in the list (a stash) in the details pane. */
  async showCommit(oid: string) {
    this.view = 'commits';
    this.selectedIndex = null;
    this.selectedOid = oid;
    await this.loadDetails(oid);
  }

  async loadHistory(reload: boolean) {
    try {
      const h = await ipc.repoHistory(this.id, reload);
      this.#generation++;
      this.#pages.clear();
      // Rows move on a reload.
      this.multi.clear();
      this.#loading.clear();
      this.count = h.count;
      this.maxWidth = Math.max(1, h.maxWidth);
      this.historyLoaded = true;
      // Rows moved: search again.
      if (this.matches) void this.searchCommits(0);
    } catch (e) {
      this.error = `Could not read history: ${e}`;
    }
  }

  /** Called when the file watcher reports a change. */
  /** What to reload next, merged from the requests made while a reload runs. */
  #pending: { refs: boolean; files: boolean } | null = null;
  #refreshing: Promise<void> | null = null;

  /** Reload what changed. One reload at a time: requests made meanwhile (file watcher,
   *  operations, focus) are merged into one more. Resolves when this request is done. */
  refresh(change: { refs: boolean; files: boolean }): Promise<void> {
    this.#pending = {
      refs: change.refs || (this.#pending?.refs ?? false),
      files: change.files || (this.#pending?.files ?? false),
    };
    this.#refreshing ??= (async () => {
      while (this.#pending) {
        const next = this.#pending;
        this.#pending = null;
        await this.#reload(next).catch((e) => console.error('refresh failed', e));
      }
    })().finally(() => (this.#refreshing = null));
    return this.#refreshing;
  }

  async #reload(change: { refs: boolean; files: boolean }) {
    if (change.refs) {
      const selected = this.selectedOid;
      const made = this.#selections;
      this.info = await ipc.repoInfo(this.id).catch(() => this.info);
      await Promise.all([this.loadRefs(), this.loadHistory(true)]);
      // Keep the same commit selected if it still exists, unless the user picked another
      // one while this reloaded.
      const index = selected ? await ipc.repoFindCommit(this.id, selected).catch(() => null) : null;
      if (made !== this.#selections) {
        // Their choice stands.
      } else if (index !== null) this.selectedIndex = index;
      else if (this.count > 0) await this.selectHead();
      else this.clearSelection();
    }
    if (change.files) await Promise.all([this.loadStatus(), this.loadCaseProblems()]);
    await this.loadOperation();
  }

  /** Look for file names only case tells apart (one check at a time). */
  loadCaseProblems(): Promise<void> {
    if (this.info.bare) return Promise.resolve();
    this.#caseCheck ??= ipc
      .repoCaseProblems(this.id)
      .then((p) => void (this.caseProblems = p.clashes.length || p.renamed.length ? p : null))
      .catch(() => {})
      .finally(() => (this.#caseCheck = null));
    return this.#caseCheck;
  }

  /** Record renames made on disk only in case, so the repository has the new names. */
  async recordCaseRenames(renames: { path: string; disk: string }[]) {
    await this.run(async () => {
      for (const r of renames) await ipc.repoCaseRename(this.id, r.path, r.disk);
    }, true);
    await this.loadCaseProblems();
  }

  // ---- Search

  #searchTimer: ReturnType<typeof setTimeout> | undefined;
  #searchGeneration = 0;

  /** Filter the commit list by `filter` (after `delay` ms, so typing stays smooth). */
  searchCommits(delay = 150) {
    clearTimeout(this.#searchTimer);
    const generation = ++this.#searchGeneration;
    const query = this.filter.trim();
    if (!query) {
      this.matches = null;
      return;
    }
    this.#searchTimer = setTimeout(async () => {
      const matches = await ipc.repoSearch(this.id, query).catch(() => [] as number[]);
      if (generation !== this.#searchGeneration) return;
      this.matches = matches;
      // Keep the selection when it still matches; otherwise show the first match.
      if (matches.length && (this.selectedIndex === null || !matches.includes(this.selectedIndex))) {
        await this.select(matches[0]);
        this.revealRequest++;
      }
    }, delay);
  }

  /** Select the next (or previous) matching commit. */
  async gotoMatch(back: boolean) {
    const target = this.matches ? nextMatch(this.matches, this.selectedIndex, back) : null;
    if (target === null) return;
    await this.select(target);
    this.revealRequest++;
  }

  clearFilter() {
    this.filter = '';
    this.searchCommits();
  }

  /** Show one author's commits (from the Contributors view). */
  showAuthor(email: string) {
    this.view = 'commits';
    this.filter = email;
    this.searchCommits(0);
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
      if (generation === this.#generation) {
        this.#pages.set(page, rows);
        // Keep the pages near this one (a long scroll through a big history would
        // otherwise keep every row loaded).
        if (this.#pages.size > MAX_PAGES)
          for (const p of [...this.#pages.keys()].sort((a, b) => Math.abs(b - page) - Math.abs(a - page)).slice(0, this.#pages.size - MAX_PAGES))
            this.#pages.delete(p);
      }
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

  /** Cmd/Ctrl-click: add a commit to the selection, or take it out. */
  async toggleSelect(index: number) {
    if (this.multi.size === 0 && this.selectedIndex !== null && this.selectedIndex !== index) {
      const current = await this.rowAsync(this.selectedIndex);
      if (current) this.multi.set(this.selectedIndex, current);
    }
    if (this.multi.has(index)) {
      this.multi.delete(index);
      const rest = [...this.multi.keys()];
      if (rest.length === 1) this.multi.clear();
      // The commit shown was the one taken out: show one that is still selected.
      if (this.selectedIndex === index && rest.length) await this.select(rest[rest.length - 1], true);
      return;
    }
    const row = await this.rowAsync(index);
    if (!row) return;
    if (this.multi.size) this.multi.set(index, row);
    await this.select(index);
  }

  /** Shift-click: select the commits from the selected one to `index` (at most 1,000). */
  async selectRange(index: number, positions: number[] | null) {
    const anchor = this.selectedIndex;
    if (anchor === null || anchor === index) return this.select(index);
    this.#selections++;
    const range = ++this.#ranges;
    this.rangeEnd = index;
    // `positions` lists the rows shown (when filtered by a search); otherwise every row.
    const from = positions ? positions.indexOf(anchor) : anchor;
    const to = positions ? positions.indexOf(index) : index;
    if (from < 0 || to < 0) return this.select(index);
    const lo = Math.min(from, to);
    const hi = Math.min(Math.max(from, to), lo + 999);
    // Built aside, so a newer range (fast Shift-clicks) isn't mixed with this one.
    const rows = new Map<number, HistoryRow>();
    for (let p = lo; p <= hi; p++) {
      const i = positions ? positions[p] : p;
      const row = await this.rowAsync(i);
      if (range !== this.#ranges) return;
      if (row) rows.set(i, row);
    }
    this.multi.clear();
    for (const [i, row] of rows) this.multi.set(i, row);
  }

  /** The selected commits, newest first (as listed). */
  get selectedRows(): HistoryRow[] {
    return [...this.multi.entries()].sort((a, b) => a[0] - b[0]).map(([, r]) => r);
  }

  /** Select one commit; `keepRange` keeps a Shift-selection's far end (Ctrl-clicks). */
  async select(index: number, keepRange = false) {
    if (index < 0 || index >= this.count) return;
    this.view = 'commits';
    this.#selections++;
    if (!keepRange) this.rangeEnd = null;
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
