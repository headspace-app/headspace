// Typed wrappers over the Rust commands (src-tauri/src/*.rs). Types mirror crates/git
// (camelCase) and crates/config (snake_case, as stored on disk).
import { Channel, invoke } from '@tauri-apps/api/core';
import type { Settings } from './settings.svelte';

export interface AppInfo {
  name: string;
  version: string;
  /** Release builds know where updates are published; development builds don't. */
  updatesConfigured: boolean;
}

export const appInfo = () => invoke<AppInfo>('app_info');
/** `git --version`; fails when git can't be found or run. */
export const gitCheck = () => invoke<string>('git_check');
export const settingsGet = () => invoke<{ settings: Settings; warning: string | null }>('settings_get');
export const settingsSave = (settings: Settings) => invoke<Settings>('settings_save', { settings });

// ---- Remembered state (crates/config/src/state.rs)

export interface AppState {
  version: number;
  recent: string[];
  open_tabs: string[];
  active_tab: number | null;
  library: Library;
  /** Named sets of tabs; the current one's tabs are `open_tabs`. */
  workspaces: WorkspaceEntry[];
  /** The current workspace's id. */
  workspace: number;
}

export interface WorkspaceEntry {
  id: number;
  name: string;
  /** Its tabs while it isn't the current one. */
  open_tabs: string[];
  active_tab: number | null;
}

export const workspaceCreate = (name: string) => invoke<AppState>('workspace_create', { name });
export const workspaceRename = (id: number, name: string) => invoke<AppState>('workspace_rename', { id, name });
/** Switch, keeping the tabs open now for the workspace being left. */
export const workspaceSwitch = (id: number, openTabs: string[], activeTab: number | null) =>
  invoke<AppState>('workspace_switch', { id, openTabs, activeTab });
export const workspaceDelete = (id: number, openTabs: string[], activeTab: number | null) =>
  invoke<AppState>('workspace_delete', { id, openTabs, activeTab });

/** The Repository Manager's repositories in user folders (state.json, snake_case). */
export interface Library {
  folders: LibraryFolder[];
  repos: LibraryRepo[];
}
export interface LibraryFolder {
  id: number;
  name: string;
  parent: number | null;
}
export interface LibraryRepo {
  path: string;
  folder: number | null;
}

export const librarySave = (library: Library) => invoke<AppState>('library_save', { library });

export const stateGet = () => invoke<AppState>('state_get');
export const stateSaveTabs = (openTabs: string[], activeTab: number | null) =>
  invoke<AppState>('state_save_tabs', { openTabs, activeTab });
export const recentRemove = (path: string) => invoke<AppState>('recent_remove', { path });

// ---- Repositories (crates/git, src-tauri/src/repo.rs)

export type RepoId = number;

export interface Head {
  branch: string | null;
  oid: string | null;
  detached: boolean;
  unborn: boolean;
  upstream: string | null;
  ahead: number;
  behind: number;
}

export interface RepoInfo {
  path: string;
  gitDir: string;
  name: string;
  bare: boolean;
  head: Head;
  state: string;
}

export interface BranchRef {
  name: string;
  oid: string;
  isHead: boolean;
  upstream: string | null;
  upstreamGone: boolean;
  ahead: number;
  behind: number;
  last: LastCommit | null;
}

/** The commit a branch points to. */
export interface LastCommit {
  summary: string;
  author: string;
  time: number;
}

export interface RemoteBranch {
  name: string;
  fullName: string;
  oid: string;
  last: LastCommit | null;
}

export interface RemoteRefs {
  name: string;
  url: string | null;
  branches: RemoteBranch[];
}

export interface Stash {
  index: number;
  message: string;
  oid: string;
}

export interface Refs {
  branches: BranchRef[];
  remotes: RemoteRefs[];
  tags: { name: string; oid: string }[];
  stashes: Stash[];
  submodules: Submodule[];
  worktrees: Worktree[];
}

export type SubmoduleState = 'uninitialized' | 'clean' | 'newCommits' | 'dirty';

export interface Submodule {
  name: string;
  /** Relative to the repository's folder. */
  path: string;
  url: string | null;
  state: SubmoduleState;
}

export interface Worktree {
  name: string;
  path: string;
  /** null when detached. */
  branch: string | null;
  locked: boolean;
  /** Its folder is gone. */
  missing: boolean;
}

export type Edge =
  | { kind: 'pass'; from: number; to: number; color: number }
  | { kind: 'in'; from: number; color: number }
  | { kind: 'out'; to: number; color: number };

export interface GraphRow {
  lane: number;
  color: number;
  edges: Edge[];
  width: number;
}

export type RefLabelKind = 'head' | 'branch' | 'remote' | 'tag';

export interface RefLabel {
  name: string;
  kind: RefLabelKind;
  current: boolean;
}

export interface HistoryRow {
  oid: string;
  summary: string;
  authorName: string;
  authorEmail: string;
  time: number;
  parents: string[];
  graph: GraphRow;
  refs: RefLabel[];
}

export interface Signature {
  name: string;
  email: string;
  time: number;
  offsetMinutes: number;
}

export type FileStatus =
  | 'added'
  | 'modified'
  | 'deleted'
  | 'renamed'
  | 'copied'
  | 'typeChanged'
  | 'untracked'
  | 'conflicted';

export interface FileChange {
  path: string;
  oldPath: string | null;
  status: FileStatus;
  additions: number;
  deletions: number;
  binary: boolean;
}

export interface CommitDetails {
  oid: string;
  parents: string[];
  author: Signature;
  committer: Signature;
  summary: string;
  body: string;
  refs: RefLabel[];
  files: FileChange[];
}

export type LineKind = 'context' | 'added' | 'deleted';

export interface DiffLine {
  kind: LineKind;
  old: number | null;
  new: number | null;
  text: string;
  changes: [number, number][];
  noNewline: boolean;
}

export interface Hunk {
  header: string;
  oldStart: number;
  oldLines: number;
  newStart: number;
  newLines: number;
  lines: DiffLine[];
}

export interface FileDiff {
  path: string;
  oldPath: string | null;
  status: FileStatus;
  binary: boolean;
  image: boolean;
  tooLarge: boolean;
  hunks: Hunk[];
  /** A Git LFS pointer file: the large file's versions (null on a side that isn't one). */
  lfs: { old: LfsPointer | null; new: LfsPointer | null } | null;
}

export interface LfsPointer {
  oid: string;
  size: number;
}

export interface DiffOptions {
  /** Unchanged lines around changes; null shows the entire file. */
  context: number | null;
  ignoreWhitespace: boolean;
  force?: boolean;
}

export type BlobContent = { kind: 'text'; text: string } | { kind: 'image' } | { kind: 'binary' } | { kind: 'tooLarge' };

export interface Blob {
  path: string;
  size: number;
  content: BlobContent;
}

/** Pinned and hidden branches of a repository (full ref names: `refs/heads/main`). */
export interface BranchPrefs {
  pinned: string[];
  hidden: string[];
}

export const repoOpen = (path: string) => invoke<{ id: RepoId; info: RepoInfo; branchPrefs: BranchPrefs }>('repo_open', { path });
export const repoSaveBranchPrefs = (id: RepoId, prefs: BranchPrefs) => invoke<void>('repo_save_branch_prefs', { id, prefs });
export const repoClose = (id: RepoId) => invoke<void>('repo_close', { id });
export const repoInfo = (id: RepoId) => invoke<RepoInfo>('repo_info', { id });
export const repoChangeCount = (id: RepoId) => invoke<number>('repo_change_count', { id });
export const repoRefs = (id: RepoId) => invoke<Refs>('repo_refs', { id });
export const repoHistory = (id: RepoId, reload: boolean) =>
  invoke<{ count: number; maxWidth: number }>('repo_history', { id, reload });
export const repoHistoryPage = (id: RepoId, start: number, count: number) =>
  invoke<HistoryRow[]>('repo_history_page', { id, start, count });
export const repoFindCommit = (id: RepoId, oid: string) => invoke<number | null>('repo_find_commit', { id, oid });
export const repoCommit = (id: RepoId, oid: string) => invoke<CommitDetails>('repo_commit', { id, oid });
export const repoFileDiff = (id: RepoId, oid: string, path: string, options: DiffOptions) =>
  invoke<FileDiff>('repo_file_diff', { id, oid, path, options });
export const repoTree = (id: RepoId, oid: string) => invoke<string[]>('repo_tree', { id, oid });
export const repoBlob = (id: RepoId, oid: string, path: string) => invoke<Blob>('repo_blob', { id, oid, path });
export const repoBlobBytes = (id: RepoId, oid: string, path: string, side: 'old' | 'new') =>
  invoke<ArrayBuffer>('repo_blob_bytes', { id, oid, path, side });
export const cloneDefaultName = (url: string) => invoke<string>('clone_default_name', { url });

export function repoClone(url: string, parent: string, name: string, onProgress: (line: string) => void) {
  const progress = new Channel<string>();
  progress.onmessage = onProgress;
  return invoke<string>('repo_clone', { url, parent, name, progress });
}

// ---- Working copy (crates/git/src/working.rs, src-tauri/src/working.rs)

export interface StatusFile {
  path: string;
  oldPath: string | null;
  status: FileStatus;
}

export interface WorkingStatus {
  unstaged: StatusFile[];
  staged: StatusFile[];
}

/** A changed line: deleted lines by old line number, added lines by new line number. */
export interface LineRef {
  kind: 'added' | 'deleted';
  line: number;
}

export type LineAction = 'stage' | 'unstage' | 'discard';

export const repoStatus = (id: RepoId) => invoke<WorkingStatus>('repo_status', { id });
export const repoWorkingDiff = (id: RepoId, path: string, staged: boolean, options: DiffOptions) =>
  invoke<FileDiff>('repo_working_diff', { id, path, staged, options });
export const repoWorkingBytes = (id: RepoId, path: string, staged: boolean, side: 'old' | 'new') =>
  invoke<ArrayBuffer>('repo_working_bytes', { id, path, staged, side });
export const repoStage = (id: RepoId, paths: string[]) => invoke<void>('repo_stage', { id, paths });
export const repoUnstage = (id: RepoId, paths: string[]) => invoke<void>('repo_unstage', { id, paths });
export const repoDiscard = (id: RepoId, paths: string[]) => invoke<void>('repo_discard', { id, paths });
export const repoApplyLines = (id: RepoId, path: string, action: LineAction, lines: LineRef[]) =>
  invoke<void>('repo_apply_lines', { id, path, action, lines });
export const repoCreateCommit = (id: RepoId, message: string, amend: boolean) =>
  invoke<void>('repo_create_commit', { id, message, amend });
export const repoHeadMessage = (id: RepoId) => invoke<string>('repo_head_message', { id });
export const repoStashSave = (id: RepoId, message: string, includeUntracked: boolean, keepIndex: boolean) =>
  invoke<void>('repo_stash_save', { id, message, includeUntracked, keepIndex });
/** A stash is found by its commit (`oid`); `index` is where it was listed. */
export const repoStashApply = (id: RepoId, index: number, oid: string, pop: boolean) =>
  invoke<void>('repo_stash_apply', { id, index, oid, pop });
export const repoStashDrop = (id: RepoId, index: number, oid: string) => invoke<void>('repo_stash_drop', { id, index, oid });
export const repoSwitchBranch = (id: RepoId, branch: string) => invoke<void>('repo_switch_branch', { id, branch });
export const repoIgnore = (id: RepoId, pattern: string) => invoke<void>('repo_ignore', { id, pattern });
export const repoReveal = (id: RepoId, path: string) => invoke<void>('repo_reveal', { id, path });

export interface RepoChanged {
  id: RepoId;
  refs: boolean;
  files: boolean;
}

// ---- Branches, remotes, merge and rebase (crates/git/src/ops.rs, src-tauri/src/ops.rs)

/** Conflicts leave the repository mid-operation; they are not an error. */
export type Outcome = 'done' | 'conflicts';
export type PullMode = 'merge' | 'rebase' | 'fastForwardOnly';
export type MergeMode = 'default' | 'noFastForward' | 'fastForwardOnly' | 'squash';

export interface PushOptions {
  remote: string;
  branch: string;
  remoteBranch: string;
  setUpstream: boolean;
  force: boolean;
  tags: boolean;
}

/** A merge, rebase, cherry-pick or revert in progress. */
export interface Operation {
  state: string;
  ours: string;
  theirs: string;
  message: string | null;
  step: [number, number] | null;
  /** An interactive rebase stopped at an `edit` step. */
  editing: boolean;
}

export type SideChange = 'added' | 'modified' | 'deleted';
export interface ConflictSides {
  ours: SideChange;
  theirs: SideChange;
  /** An image (by extension): the sides can be previewed. */
  image: boolean;
}

export interface AskpassPrompt {
  request: number;
  prompt: string;
  secret: boolean;
}

const channel = (onProgress: (line: string) => void) => {
  const c = new Channel<string>();
  c.onmessage = onProgress;
  return c;
};

export const repoFetch = (id: RepoId, remote: string | null, prune: boolean, tags: boolean, onProgress: (l: string) => void) =>
  invoke<void>('repo_fetch', { id, remote, prune, tags, progress: channel(onProgress) });
export const repoPull = (
  id: RepoId,
  source: { remote: string; branch: string } | null,
  mode: PullMode,
  autostash: boolean,
  onProgress: (l: string) => void,
) =>
  invoke<Outcome>('repo_pull', {
    id,
    remote: source?.remote ?? null,
    branch: source?.branch ?? null,
    mode,
    autostash,
    progress: channel(onProgress),
  });
export const repoPush = (id: RepoId, options: PushOptions, onProgress: (l: string) => void) =>
  invoke<void>('repo_push', { id, options, progress: channel(onProgress) });
export const repoPushRefs = (id: RepoId, remote: string, refs: string[], del: boolean, onProgress: (l: string) => void) =>
  invoke<void>('repo_push_refs', { id, remote, refs, delete: del, progress: channel(onProgress) });
export const repoCancel = (id: RepoId) => invoke<void>('repo_cancel', { id });

export const repoCreateBranch = (id: RepoId, name: string, start: string | null, checkout: boolean) =>
  invoke<void>('repo_create_branch', { id, name, start, checkout });
export const repoDeleteBranch = (id: RepoId, name: string, force: boolean) =>
  invoke<void>('repo_delete_branch', { id, name, force });
/** Fast-forward `branch` to `onto` without checking it out (or with a merge if it is). */
export const repoFastForwardBranch = (id: RepoId, branch: string, onto: string) =>
  invoke<void>('repo_fast_forward_branch', { id, branch, onto });
export const repoRenameBranch = (id: RepoId, old: string, name: string) =>
  invoke<void>('repo_rename_branch', { id, old, new: name });
export const repoSetUpstream = (id: RepoId, branch: string, upstream: string | null) =>
  invoke<void>('repo_set_upstream', { id, branch, upstream });
export const repoSwitchDetached = (id: RepoId, rev: string) => invoke<void>('repo_switch_detached', { id, rev });
export const repoSwitchStashing = (id: RepoId, branch: string) => invoke<void>('repo_switch_stashing', { id, branch });

export const repoMerge = (id: RepoId, rev: string, mode: MergeMode) => invoke<Outcome>('repo_merge', { id, rev, mode });
export const repoRebase = (id: RepoId, onto: string, autostash: boolean, keepMerges: boolean) =>
  invoke<Outcome>('repo_rebase', { id, onto, autostash, keepMerges });
export const repoOperation = (id: RepoId) => invoke<Operation | null>('repo_operation', { id });
export const repoContinue = (id: RepoId) => invoke<Outcome>('repo_continue', { id });
export const repoSkip = (id: RepoId) => invoke<Outcome>('repo_skip', { id });
export const repoAbort = (id: RepoId) => invoke<void>('repo_abort', { id });

export const repoConflict = (id: RepoId, path: string) => invoke<ConflictSides>('repo_conflict', { id, path });
/** One side's version of a conflicted file. */
export const repoConflictBytes = (id: RepoId, path: string, ours: boolean) => invoke<ArrayBuffer>('repo_conflict_bytes', { id, path, ours });
/** Keep both versions: theirs is saved next to the file; returns its path. */
export const repoKeepBoth = (id: RepoId, path: string) => invoke<string>('repo_keep_both', { id, path });
/** Resolve a conflict with the contents of another file. */
export const repoResolveWithFile = (id: RepoId, path: string, source: string) => invoke<void>('repo_resolve_with_file', { id, path, source });
/** Messages of your recent commits on the current branch, newest first. */
export const repoRecentMessages = (id: RepoId) => invoke<string[]>('repo_recent_messages', { id });
export const repoTakeSide = (id: RepoId, path: string, ours: boolean) => invoke<void>('repo_take_side', { id, path, ours });
export const repoMergeTool = (id: RepoId, path: string) => invoke<void>('repo_merge_tool', { id, path });

export const repoCreateTag = (id: RepoId, name: string, target: string, message: string | null) =>
  invoke<void>('repo_create_tag', { id, name, target, message });
export const repoDeleteTag = (id: RepoId, name: string) => invoke<void>('repo_delete_tag', { id, name });

export const repoAddRemote = (id: RepoId, name: string, url: string) => invoke<void>('repo_add_remote', { id, name, url });
export const repoEditRemote = (id: RepoId, name: string, newName: string, url: string) =>
  invoke<void>('repo_edit_remote', { id, name, newName, url });
export const repoRemoveRemote = (id: RepoId, name: string) => invoke<void>('repo_remove_remote', { id, name });
export const repoOpenTerminal = (id: RepoId) => invoke<void>('repo_open_terminal', { id });

export const askpassAnswer = (request: number, answer: string | null) => invoke<void>('askpass_answer', { request, answer });

// ---- History tools (crates/git/src/{rewrite,inspect,history}.rs, src-tauri/src/history.rs)

export type ResetMode = 'soft' | 'mixed' | 'hard';
export type RebaseAction = 'pick' | 'reword' | 'edit' | 'squash' | 'fixup' | 'drop';

export interface RebaseStep {
  oid: string;
  action: RebaseAction;
  message: string | null;
}

export interface PlanCommit {
  oid: string;
  summary: string;
  message: string;
  authorName: string;
  authorEmail: string;
  time: number;
}

export interface RebasePlan {
  branch: string;
  /** `null`: from the first commit. */
  onto: string | null;
  /** Oldest first. */
  commits: PlanCommit[];
}

export interface BlameCommit {
  /** All zeros for lines not committed yet. */
  oid: string;
  authorName: string;
  authorEmail: string;
  time: number;
  summary: string;
  path: string;
  /** The parent and the file's path there; null when this commit added the file. */
  previous: { oid: string; path: string } | null;
}

export interface Blame {
  commits: BlameCommit[];
  lines: { commit: number; originalLine: number; text: string }[];
}

export interface FileRevision {
  oid: string;
  authorName: string;
  authorEmail: string;
  time: number;
  summary: string;
  path: string;
  oldPath: string | null;
  status: FileStatus;
}

export interface Contributor {
  name: string;
  email: string;
  commits: number;
  first: number;
  last: number;
  /** Commits per week over the last 52 weeks, oldest first. */
  weeks: number[];
}

/** Commits are applied in the order given (oldest first). */
export const repoCherryPick = (id: RepoId, oids: string[], noCommit: boolean, mainline: boolean) =>
  invoke<Outcome>('repo_cherry_pick', { id, oids, noCommit, mainline });
/** Commits are undone in the order given (newest first). */
export const repoRevert = (id: RepoId, oids: string[], noCommit: boolean, mainline: boolean) =>
  invoke<Outcome>('repo_revert', { id, oids, noCommit, mainline });
export const repoReset = (id: RepoId, rev: string, mode: ResetMode) => invoke<void>('repo_reset', { id, rev, mode });
export const repoRebasePlan = (id: RepoId, base: string | null) => invoke<RebasePlan>('repo_rebase_plan', { id, base });
export const repoRebaseInteractive = (id: RepoId, onto: string | null, steps: RebaseStep[], autostash: boolean) =>
  invoke<Outcome>('repo_rebase_interactive', { id, onto, steps, autostash });
export const repoBlame = (id: RepoId, path: string, rev: string | null) => invoke<Blame>('repo_blame', { id, path, rev });
export const repoFileHistory = (id: RepoId, path: string, rev: string | null) =>
  invoke<FileRevision[]>('repo_file_history', { id, path, rev });
/** Rows of the commit list whose subject, author or SHA matches. */
export const repoSearch = (id: RepoId, query: string) => invoke<number[]>('repo_search', { id, query });
export const repoContributors = (id: RepoId) => invoke<Contributor[]>('repo_contributors', { id });
export const repoReadFile = (id: RepoId, path: string) => invoke<string>('repo_read_file', { id, path });
export const repoResolveFile = (id: RepoId, path: string, content: string) =>
  invoke<void>('repo_resolve_file', { id, path, content });

// ---- Accounts and pull requests (Phase 6)

export const openUrl = (url: string) => invoke<void>('open_url', { url });

/** A hosting service: GitHub (and GitHub Enterprise), GitLab (and self-managed), Bitbucket Cloud. */
export type Service = 'github' | 'gitlab' | 'bitbucket';

export interface Account {
  /** `<service>:<host>:<login>`. */
  id: string;
  provider: Service;
  host: string;
  login: string;
  name: string | null;
  /** Bitbucket: the Atlassian account's email. */
  email?: string | null;
}

export interface AccountList {
  accounts: Account[];
  /** Signing in with the browser is set up in this build (github.com). */
  browserSignIn: boolean;
}

export interface DeviceCode {
  deviceCode: string;
  userCode: string;
  verificationUri: string;
  expiresIn: number;
  interval: number;
}

export const accountsList = () => invoke<AccountList>('accounts_list');
export const accountAddToken = (provider: Service, host: string, token: string, email: string | null) =>
  invoke<Account>('account_add_token', { provider, host, token, email });
export const accountSignInStart = () => invoke<DeviceCode>('account_sign_in_start');
export const accountSignInFinish = (code: DeviceCode) => invoke<Account>('account_sign_in_finish', { code });
export const accountSignInCancel = () => invoke<void>('account_sign_in_cancel');
export const accountRemove = (id: string) => invoke<void>('account_remove', { id });

export interface RemoteRepo {
  host: string;
  owner: string;
  name: string;
}

export interface HostedRemote {
  remote: string;
  repo: RemoteRepo;
  webUrl: string;
  /** A well-known host, or one with a signed-in account; null: not a known service. */
  service: Service | null;
  account: Account | null;
}

export type PullState = 'open' | 'closed' | 'all';

export interface PullSummary {
  number: number;
  title: string;
  state: 'open' | 'closed' | 'merged';
  draft: boolean;
  author: string;
  created: number;
  updated: number;
  headRef: string;
  /** `owner/name` of the repository with the changes; null when it was deleted. */
  headRepo: string | null;
  headSha: string;
  baseRef: string;
  url: string;
  labels: string[];
  reviewers: string[];
}

export interface PullDetail extends PullSummary {
  body: string;
  additions: number;
  deletions: number;
  changedFiles: number;
  commits: number;
  mergeable: boolean | null;
}

export interface PullFile {
  path: string;
  previousPath: string | null;
  status: 'added' | 'removed' | 'modified' | 'renamed' | 'copied' | 'changed' | 'unchanged';
  additions: number;
  deletions: number;
  patch: string | null;
}

export interface PullCommit {
  sha: string;
  summary: string;
  author: string;
  time: number;
}

export interface Review {
  author: string;
  state: 'APPROVED' | 'CHANGES_REQUESTED' | 'COMMENTED' | 'DISMISSED' | 'PENDING';
  time: number;
}

export type CheckState = 'success' | 'failure' | 'pending' | 'neutral' | 'skipped';

export interface Check {
  name: string;
  state: CheckState;
  detail: string | null;
  url: string | null;
}

export interface PullView {
  detail: PullDetail;
  files: PullFile[];
  commits: PullCommit[];
  reviews: Review[];
  checks: Check[];
  checksError: string | null;
  comments: Comment[];
  reviewComments: ReviewComment[];
  mergeMethods: MergeMethod[];
  /** Parts that couldn't be read (the rest is shown). */
  problems: string[];
}

export interface Comment {
  id: number;
  author: string;
  body: string;
  time: number;
  url: string;
}

/** A comment on a line of a pull request's diff. */
export interface ReviewComment extends Comment {
  path: string;
  /** The line in the current diff; null when the code changed since (outdated). */
  line: number | null;
  originalLine: number | null;
  side: 'RIGHT' | 'LEFT';
  /** The thread it is in (its first comment's id; GitLab: the discussion's id). */
  thread: string;
}

/** A new comment on a diff line. */
export interface NewLineComment {
  body: string;
  path: string;
  /** The path before the pull request, when renamed. */
  oldPath: string | null;
  line: number;
  side: 'RIGHT' | 'LEFT';
  /** An unchanged line's number on the other side. */
  otherLine: number | null;
}

export type MergeMethod = 'merge' | 'squash' | 'rebase';
export type ReviewEvent = 'approve' | 'requestChanges' | 'comment';

export interface NewPull {
  title: string;
  body: string;
  head: string;
  base: string;
  draft: boolean;
}

export interface PullDefaults {
  base: string | null;
  branches: string[];
}

export const repoHostedRemotes = (id: RepoId) => invoke<HostedRemote[]>('repo_hosted_remotes', { id });
export const repoPullRequests = (id: RepoId, remote: string, state: PullState, page: number) =>
  invoke<PullSummary[]>('repo_pull_requests', { id, remote, state, page });
export const repoMergePullRequest = (
  id: RepoId,
  remote: string,
  number: number,
  merge: { method: MergeMethod; title: string; message: string; sha: string },
  deleteBranch: string | null,
) => invoke<string | null>('repo_merge_pull_request', { id, remote, number, merge, deleteBranch });
export const repoSetPullRequestOpen = (id: RepoId, remote: string, number: number, open: boolean) =>
  invoke<PullSummary>('repo_set_pull_request_open', { id, remote, number, open });
export const repoPullRequestComment = (id: RepoId, remote: string, number: number, body: string) =>
  invoke<Comment>('repo_pull_request_comment', { id, remote, number, body });
/** A comment on a diff line, or (with `thread`) an answer in that thread. */
export const repoPullRequestLineComment = (
  id: RepoId,
  remote: string,
  number: number,
  sha: string,
  comment: NewLineComment,
  thread: string | null,
) => invoke<ReviewComment>('repo_pull_request_line_comment', { id, remote, number, sha, comment, thread });
export const repoPullRequestReview = (id: RepoId, remote: string, number: number, event: ReviewEvent, body: string) =>
  invoke<void>('repo_pull_request_review', { id, remote, number, event, body });
/** Open pull requests of the hosted remotes with an account, for the branch list. */
export const repoBranchPullRequests = (id: RepoId) => invoke<{ remote: string; pull: PullSummary }[]>('repo_branch_pull_requests', { id });
export const repoPullRequest = (id: RepoId, remote: string, number: number) =>
  invoke<PullView>('repo_pull_request', { id, remote, number });
export const repoCreatePullRequest = (id: RepoId, remote: string, pull: NewPull) =>
  invoke<PullSummary>('repo_create_pull_request', { id, remote, pull });
export const repoPullRequestDefaults = (id: RepoId, remote: string) =>
  invoke<PullDefaults>('repo_pull_request_defaults', { id, remote });
/** False: the local branch has commits of its own and was not updated. */
export const repoCheckoutPullRequest = (
  id: RepoId,
  remote: string,
  number: number,
  head: string | null,
  headRepo: string | null,
  headRef: string,
  branch: string,
  onProgress: (l: string) => void,
) => invoke<boolean>('repo_checkout_pull_request', { id, remote, number, head, headRepo, headRef, branch, progress: channel(onProgress) });

// ---- Repository Manager, Preferences (Phase 7)

export interface RemoteLink {
  name: string;
  url: string;
  webUrl: string | null;
  /** On GitHub, GitLab or Bitbucket: their Issues and Pull Requests pages. */
  issuesUrl: string | null;
  pullsUrl: string | null;
}

export interface RepoSummary {
  path: string;
  name: string;
  branch: string | null;
  detached: boolean;
  changedFiles: number;
  size: number;
  commits: number;
  firstCommit: number | null;
  lastCommit: number | null;
  remotes: RemoteLink[];
  readmeName: string | null;
  readmeHtml: string | null;
}

export interface FileType {
  ext: string;
  files: number;
  bytes: number;
}

export interface Statistics {
  /** `[YYYY-MM, commits]`, oldest first. */
  months: [string, number][];
  types: FileType[];
  files: number;
}

export interface Identity {
  name: string;
  email: string;
}

export const repoSummary = (path: string) => invoke<RepoSummary>('repo_summary', { path });
export const repoStatistics = (path: string) => invoke<Statistics>('repo_statistics', { path });
export const reposScan = (dir: string) => invoke<string[]>('repos_scan', { dir });
export const repoInit = (path: string) => invoke<void>('repo_init', { path });
export const gitIdentity = () => invoke<Identity>('git_identity');
export const gitSetIdentity = (name: string, email: string) => invoke<void>('git_set_identity', { name, email });
/** A repository's own name and email (empty: it uses the global ones, also given). */
export const repoIdentity = (path: string) => invoke<Identity & { global: Identity }>('repo_identity', { path });
export const repoSetIdentity = (path: string, name: string, email: string) => invoke<void>('repo_set_identity', { path, name, email });

/** A repository's state for the badges in the Repository Manager's list. */
export interface RepoBadge {
  path: string;
  /** The folder is gone or no longer a repository. */
  missing: boolean;
  branch: string | null;
  detached: boolean;
  ahead: number;
  behind: number;
  changes: number;
  /** A merge, rebase or the like is in progress. */
  busy: boolean;
}
export const reposStatus = (paths: string[]) => invoke<RepoBadge[]>('repos_status', { paths });

/** Shortcut changes to and from a file. */
export const shortcutsExport = (path: string, shortcuts: Record<string, string>) => invoke<void>('shortcuts_export', { path, shortcuts });
export const shortcutsImport = (path: string) => invoke<Record<string, string>>('shortcuts_import', { path });
/** Markdown as HTML that is safe to insert (raw HTML dropped, only web links). */
export const markdownRender = (text: string, base: string | null) => invoke<string>('markdown_render', { text, base });
export const repoFetchQuietly = (id: RepoId) => invoke<void>('repo_fetch_quietly', { id });
/** macOS: the menu bar's command shortcuts off while Preferences records one. */
export const menuShortcuts = (enabled: boolean) => invoke<void>('menu_shortcuts', { enabled });

// ---- Submodules, worktrees, Git LFS, git flow (src-tauri/src/linked.rs)

export const repoSubmoduleUpdate = (id: RepoId, path: string | null, onProgress: (l: string) => void) =>
  invoke<void>('repo_submodule_update', { id, path, progress: channel(onProgress) });
export const repoSubmoduleAdd = (id: RepoId, url: string, path: string, onProgress: (l: string) => void) =>
  invoke<void>('repo_submodule_add', { id, url, path, progress: channel(onProgress) });
export const repoSubmoduleSync = (id: RepoId) => invoke<void>('repo_submodule_sync', { id });
export const repoSubmoduleRemove = (id: RepoId, path: string) => invoke<void>('repo_submodule_remove', { id, path });

export type WorktreeCheckout =
  | { kind: 'branch'; name: string }
  | { kind: 'newBranch'; name: string; start: string }
  | { kind: 'detached'; rev: string };

export const repoWorktreeFolder = (id: RepoId, branch: string) => invoke<string>('repo_worktree_folder', { id, branch });
export const repoWorktreeAdd = (id: RepoId, path: string, checkout: WorktreeCheckout) => invoke<void>('repo_worktree_add', { id, path, checkout });
export const repoWorktreeRemove = (id: RepoId, path: string, force: boolean) => invoke<void>('repo_worktree_remove', { id, path, force });
export const repoWorktreePrune = (id: RepoId) => invoke<void>('repo_worktree_prune', { id });
export const repoWorktreeLock = (id: RepoId, path: string, lock: boolean) => invoke<void>('repo_worktree_lock', { id, path, lock });

export interface LfsInfo {
  /** `git lfs version`; null when Git LFS isn't installed. */
  version: string | null;
  patterns: string[];
}

export const repoLfsInfo = (id: RepoId) => invoke<LfsInfo>('repo_lfs_info', { id });
export const repoLfsInstall = (id: RepoId) => invoke<void>('repo_lfs_install', { id });
export const repoLfsPull = (id: RepoId, onProgress: (l: string) => void) => invoke<void>('repo_lfs_pull', { id, progress: channel(onProgress) });

/** What a case-insensitive disk (macOS, Windows) does to the repository's files. */
export interface CaseProblems {
  /** Committed paths that differ only in case: only one of each can be on disk. */
  clashes: string[][];
  /** Renamed on disk only in case; git still has the old name. */
  renamed: { path: string; disk: string }[];
}
export const repoCaseProblems = (id: RepoId) => invoke<CaseProblems>('repo_case_problems', { id });
export const repoCaseRename = (id: RepoId, path: string, disk: string) => invoke<void>('repo_case_rename', { id, path, disk });

/** A file locked on the LFS server. */
export interface LfsLock {
  id: string;
  path: string;
  owner: string;
  lockedAt: number;
  /** Yours; null when the server can't tell. */
  mine: boolean | null;
}
export const repoLfsLocks = (id: RepoId, onProgress: (l: string) => void = () => {}) =>
  invoke<LfsLock[]>('repo_lfs_locks', { id, progress: channel(onProgress) });
export const repoLfsLock = (id: RepoId, path: string, lock: boolean, force: boolean, onProgress: (l: string) => void) =>
  invoke<void>('repo_lfs_lock', { id, path, lock, force, progress: channel(onProgress) });
export const repoLfsTrack = (id: RepoId, pattern: string, track: boolean) => invoke<void>('repo_lfs_track', { id, pattern, track });

export interface FlowConfig {
  main: string;
  develop: string;
  feature: string;
  release: string;
  hotfix: string;
  bugfix: string;
  support: string;
  versionTag: string;
}
export type FlowKind = 'feature' | 'bugfix' | 'release' | 'hotfix' | 'support';
export type FlowOutcome = { kind: 'done' } | { kind: 'conflicts'; remaining: string };

export const repoFlowConfig = (id: RepoId) => invoke<FlowConfig | null>('repo_flow_config', { id });
export const repoFlowInit = (id: RepoId, flow: FlowConfig) => invoke<void>('repo_flow_init', { id, flow });
/** `base`: where a support branch starts (a tag or commit). */
export const repoFlowStart = (id: RepoId, kind: FlowKind, name: string, base: string | null = null) =>
  invoke<string>('repo_flow_start', { id, kind, name, base });
export const repoFlowFinish = (id: RepoId, kind: FlowKind, name: string, tagMessage: string | null, keep: boolean) =>
  invoke<FlowOutcome>('repo_flow_finish', { id, kind, name, tagMessage, keep });
