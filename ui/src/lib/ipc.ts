// Typed wrappers over the Rust commands (src-tauri/src/*.rs). Types mirror crates/git
// (camelCase) and crates/config (snake_case, as stored on disk).
import { Channel, invoke } from '@tauri-apps/api/core';
import type { Settings } from './settings.svelte';

export interface AppInfo {
  name: string;
  version: string;
}

export const appInfo = () => invoke<AppInfo>('app_info');
export const settingsGet = () => invoke<{ settings: Settings; warning: string | null }>('settings_get');
export const settingsSave = (settings: Settings) => invoke<Settings>('settings_save', { settings });

// ---- Remembered state (crates/config/src/state.rs)

export interface AppState {
  version: number;
  recent: string[];
  open_tabs: string[];
  active_tab: number | null;
}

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
}

export interface RemoteBranch {
  name: string;
  fullName: string;
  oid: string;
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
  submodules: { name: string; path: string }[];
  worktrees: { name: string; path: string }[];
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

export const repoOpen = (path: string) => invoke<{ id: RepoId; info: RepoInfo }>('repo_open', { path });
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
export const repoStashApply = (id: RepoId, index: number, pop: boolean) =>
  invoke<void>('repo_stash_apply', { id, index, pop });
export const repoStashDrop = (id: RepoId, index: number) => invoke<void>('repo_stash_drop', { id, index });
export const repoSwitchBranch = (id: RepoId, branch: string) => invoke<void>('repo_switch_branch', { id, branch });
export const repoIgnore = (id: RepoId, pattern: string) => invoke<void>('repo_ignore', { id, pattern });
export const repoReveal = (id: RepoId, path: string) => invoke<void>('repo_reveal', { id, path });

export interface RepoChanged {
  id: RepoId;
  refs: boolean;
  files: boolean;
}
