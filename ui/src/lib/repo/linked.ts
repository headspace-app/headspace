// Submodules, worktrees, Git LFS and git flow: their dialogs, actions and context menus.
import { writeText } from '../clipboard';
import * as ipc from '../ipc';
import type { BranchRef, FlowConfig, FlowKind, LfsLock, Submodule, Worktree } from '../ipc';
import { confirmAction, confirmDanger } from '../ui/confirm';
import { form } from '../ui/form.svelte';
import { popup, type MenuEntry } from '../ui/menu';
import { tabs } from '../tabs.svelte';
import { workspace } from '../workspace.svelte';
import { refCaseClash, refNameProblem } from './refs';
import { isMac, isWindows } from '../platform';
import type { RepoTab } from './repo.svelte';

const joinPath = (base: string, rel: string) => (/^([a-zA-Z]:)?[\\/]/.test(rel) ? rel : `${base.replace(/[\\/]+$/, '')}/${rel}`);
const branchNames = (repo: RepoTab) => (repo.refs?.branches ?? []).map((b) => b.name);

// ---- Submodules

export const SUBMODULE_HINTS: Record<ipc.SubmoduleState, string> = {
  uninitialized: 'not cloned',
  clean: '',
  newCommits: 'new commits',
  dirty: 'changes',
};

export const SUBMODULE_TITLES: Record<ipc.SubmoduleState, string> = {
  uninitialized: 'Not cloned yet: Update clones it',
  clean: 'At the commit this repository records',
  newCommits: 'At another commit than this repository records: commit it here, or Update to go back',
  dirty: 'Has uncommitted changes of its own',
};

export function updateSubmodules(repo: RepoTab, path: string | null = null) {
  const what = path ?? 'submodules';
  return repo.network(`Updating ${what}…`, (p) => ipc.repoSubmoduleUpdate(repo.id, path, p));
}

/** Open a submodule in a tab (offering to clone it first). */
export async function openSubmodule(repo: RepoTab, s: Submodule) {
  if (s.state === 'uninitialized') {
    if (!(await confirmAction(`“${s.name}” isn't cloned yet. Clone it now?`, 'Clone'))) return;
    if (!(await updateSubmodules(repo, s.path))) return;
  }
  await workspace.openRepository(joinPath(repo.info.path, s.path));
}

export async function addSubmodule(repo: RepoTab) {
  const v = await form({
    title: 'Add Submodule',
    message: 'Clones a repository into a folder of this one and records which commit it is at.',
    ok: 'Add Submodule',
    fields: [
      { kind: 'text', key: 'url', label: 'Repository URL', required: true, mono: true, placeholder: 'https://github.com/owner/library.git' },
      { kind: 'text', key: 'path', label: 'Folder', mono: true, placeholder: 'Named after the repository' },
    ],
  });
  if (!v) return;
  const url = String(v.url).trim();
  const path = String(v.path).trim() || url.replace(/\.git\/?$/, '').replace(/[\\/]+$/, '').split(/[/:\\]/).pop() || '';
  const ok = await repo.network(`Adding ${path}…`, (p) => ipc.repoSubmoduleAdd(repo.id, url, path, p));
  if (ok) repo.notice = `Added “${path}”. Commit to record it (.gitmodules and the folder are staged).`;
}

async function removeSubmodule(repo: RepoTab, s: Submodule) {
  const ok = await confirmDanger(
    `Remove the submodule “${s.name}”? Its folder is deleted (including changes inside it) and the removal is staged for you to commit.`,
    'Remove',
  );
  if (ok) await repo.run(() => ipc.repoSubmoduleRemove(repo.id, s.path), true);
}

export function submoduleMenu(repo: RepoTab, s: Submodule, at?: { x: number; y: number }) {
  const idle = !repo.busy;
  void popup([
    { label: 'Open', action: () => void openSubmodule(repo, s) },
    {
      label: s.state === 'uninitialized' ? 'Clone' : 'Update to Recorded Commit',
      enabled: idle,
      action: () => void updateSubmodules(repo, s.path),
    },
    { label: 'Update All Submodules', enabled: idle, action: () => void updateSubmodules(repo) },
    { label: 'Sync URLs from .gitmodules', enabled: idle, action: () => void repo.run(() => ipc.repoSubmoduleSync(repo.id), true) },
    'separator',
    { label: 'Show in Folder', enabled: s.state !== 'uninitialized', action: () => void ipc.repoReveal(repo.id, s.path).catch((e) => (repo.notice = String(e))) },
    { label: 'Copy Path', action: () => void writeText(joinPath(repo.info.path, s.path)) },
    ...(s.url ? [{ label: 'Copy URL', action: () => void writeText(s.url!) }] : []),
    'separator',
    { label: 'Remove Submodule…', enabled: idle, action: () => void removeSubmodule(repo, s) },
  ], at);
}

// ---- Worktrees

/** Check out a branch (or a new one) in another folder, to work on two branches at once. */
/**
 * Add a worktree for `branch`, or with `remote` (origin/feature) for a new branch tracking it
 * (`branch` then names the local branch already tracking it, if any).
 */
export async function addWorktree(repo: RepoTab, branch?: string, remote?: ipc.RemoteBranch) {
  const current = repo.info.head.detached ? null : repo.info.head.branch;
  const taken = new Set([current, ...(repo.refs?.worktrees ?? []).map((w) => w.branch)]);
  const free = branchNames(repo).filter((b) => !taken.has(b));
  const NEW = '\u0000new';
  const v = await form({
    title: 'Add Worktree',
    message: 'A worktree is another folder with its own checkout of this repository, sharing its history and branches.',
    ok: 'Add Worktree',
    fields: [
      {
        kind: 'select',
        key: 'branch',
        label: 'Check out',
        value: branch && free.includes(branch) ? branch : NEW,
        options: [{ value: NEW, label: 'A new branch…' }, ...free.map((b) => ({ value: b, label: b }))],
      },
      { kind: 'text', key: 'name', label: 'New branch name', mono: true, placeholder: 'Only for a new branch', value: remote && !branch ? remote.name : '' },
      {
        kind: 'select',
        key: 'start',
        label: 'New branch from',
        value: remote?.fullName ?? current ?? 'HEAD',
        options: [
          { value: 'HEAD', label: 'HEAD (the current commit)' },
          ...(remote ? [{ value: remote.fullName, label: remote.fullName }] : []),
          ...branchNames(repo).map((b) => ({ value: b, label: b })),
        ],
      },
      { kind: 'text', key: 'path', label: 'Folder', mono: true, placeholder: 'Next to the repository: <repository>-<branch>' },
      { kind: 'checkbox', key: 'open', label: 'Open it in a new tab', value: true },
    ],
    validate: (x) => (x.branch === NEW ? branchNameProblem(repo, String(x.name ?? '')) : null),
  });
  if (!v) return;
  const isNew = v.branch === NEW;
  const name = isNew ? String(v.name).trim() : String(v.branch);
  const checkout: ipc.WorktreeCheckout = isNew ? { kind: 'newBranch', name, start: String(v.start) } : { kind: 'branch', name };
  let path = String(v.path).trim();
  try {
    if (!path) path = await ipc.repoWorktreeFolder(repo.id, name);
  } catch (e) {
    repo.notice = String(e);
    return;
  }
  const ok = await repo.run(() => ipc.repoWorktreeAdd(repo.id, path, checkout), true);
  if (ok && v.open) await workspace.openRepository(path);
}

async function removeWorktree(repo: RepoTab, w: Worktree) {
  if (!(await confirmDanger(`Remove the worktree at ${w.path}? Its folder is deleted; its branch${w.branch ? ` “${w.branch}”` : ''} and commits stay.`, 'Remove'))) return;
  try {
    await ipc.repoWorktreeRemove(repo.id, w.path, false);
  } catch (e) {
    const text = String(e);
    if (!/modified or untracked|contains modified|is dirty|locked/i.test(text)) {
      repo.notice = text;
      return;
    }
    const force = await confirmDanger(`${text}\n\nRemove it anyway? Its uncommitted changes are lost.`, 'Remove Anyway');
    if (!force) return;
    if (!(await repo.run(() => ipc.repoWorktreeRemove(repo.id, w.path, true), true))) return;
    closeTabOf(w.path);
    return;
  }
  closeTabOf(w.path);
  await repo.refresh({ refs: true, files: false });
}

/** Close the tab of a repository whose folder was just removed. */
function closeTabOf(path: string) {
  const norm = (p: string) => p.replace(/[\\/]+$/, '');
  const tab = tabs.list.find((t) => t.kind === 'repo' && norm(t.repo.info.path) === norm(path));
  if (tab) workspace.closeTab(tab.id);
}

export async function openWorktree(repo: RepoTab, w: Worktree) {
  if (w.missing) {
    repo.notice = `The folder of this worktree is gone (${w.path}). “Prune Missing Worktrees” removes it from the list.`;
    return;
  }
  await workspace.openRepository(w.path);
}

export function worktreeMenu(repo: RepoTab, w: Worktree, at?: { x: number; y: number }) {
  const idle = !repo.busy;
  void popup([
    { label: 'Open', enabled: !w.missing, action: () => void openWorktree(repo, w) },
    'separator',
    w.locked
      ? { label: 'Unlock', enabled: idle, action: () => void repo.run(() => ipc.repoWorktreeLock(repo.id, w.path, false), true) }
      : { label: 'Lock', enabled: idle, action: () => void repo.run(() => ipc.repoWorktreeLock(repo.id, w.path, true), true) },
    { label: 'Prune Missing Worktrees', enabled: idle, action: () => void repo.run(() => ipc.repoWorktreePrune(repo.id), true) },
    'separator',
    { label: 'Copy Path', action: () => void writeText(w.path) },
    'separator',
    { label: 'Remove Worktree…', enabled: idle && !w.missing && !w.locked, action: () => void removeWorktree(repo, w) },
  ], at);
}

// ---- Git LFS

export async function lfsTrack(repo: RepoTab, suggestion = '') {
  if (!repo.lfs?.version) {
    repo.notice = "Git LFS isn't installed. Install it from git-lfs.com, then reopen this repository.";
    return;
  }
  const v = await form({
    title: 'Track with Git LFS',
    message: 'Files matching the pattern are stored with Git LFS from now on (.gitattributes is updated and staged). Files already committed stay as they are.',
    ok: 'Track',
    fields: [{ kind: 'text', key: 'pattern', label: 'Pattern', value: suggestion, required: true, mono: true, placeholder: '*.psd' }],
  });
  if (!v) return;
  const ok = await repo.run(() => ipc.repoLfsTrack(repo.id, String(v.pattern).trim(), true), false);
  if (ok) await repo.loadLfs();
}

export async function lfsUntrack(repo: RepoTab, pattern: string) {
  if (!(await confirmAction(`Stop tracking “${pattern}” with Git LFS? New changes to these files are stored in git itself.`, 'Untrack'))) return;
  const ok = await repo.run(() => ipc.repoLfsTrack(repo.id, pattern, false), false);
  if (ok) await repo.loadLfs();
}

export function lfsPull(repo: RepoTab) {
  return repo.network('Downloading Git LFS files…', (p) => ipc.repoLfsPull(repo.id, p));
}

/** Lock or unlock a file on the LFS server. Another's lock is broken only when `force`. */
export async function lfsSetLock(repo: RepoTab, path: string, lock: boolean, force = false) {
  if (force) {
    const l = repo.lockOf(path);
    const who = l?.owner ? ` by ${l.owner}` : '';
    if (!(await confirmAction(`Break the lock on “${path}”${who}? They may lose work if they are changing it.`, 'Break Lock'))) return;
  }
  const what = lock ? `Locking ${path}…` : `Unlocking ${path}…`;
  const ok = await repo.network(what, (p) => ipc.repoLfsLock(repo.id, path, lock, force, p));
  if (ok) await repo.loadLfsLocks();
}

/** Lock entries for a file's menu (when the repository uses Git LFS). */
export function lfsLockEntries(repo: RepoTab, path: string): MenuEntry[] {
  if (!repo.lfs?.version || !repo.lfs.patterns.length) return [];
  const l = repo.lockOf(path);
  const idle = !repo.busy;
  if (!l) return [{ label: 'Lock File (Git LFS)', enabled: idle, action: () => void lfsSetLock(repo, path, true) }];
  if (l.mine !== false) return [{ label: 'Unlock File', enabled: idle, action: () => void lfsSetLock(repo, path, false) }];
  return [{ label: `Break ${l.owner || 'Another User'}'s Lock…`, enabled: idle, action: () => void lfsSetLock(repo, path, false, true) }];
}

export function lfsLockMenu(repo: RepoTab, l: LfsLock, at?: { x: number; y: number }) {
  void popup([...lfsLockEntries(repo, l.path), 'separator', { label: 'Copy Path', action: () => void writeText(l.path) }], at);
}

export function lfsPatternMenu(repo: RepoTab, pattern: string, at?: { x: number; y: number }) {
  void popup([
    { label: 'Untrack…', enabled: !repo.busy, action: () => void lfsUntrack(repo, pattern) },
    { label: 'Copy Pattern', action: () => void writeText(pattern) },
  ], at);
}

export function lfsMenuEntries(repo: RepoTab): MenuEntry[] {
  return [
    { label: 'Track Pattern…', enabled: !repo.busy, action: () => void lfsTrack(repo) },
    { label: 'Download LFS Files (git lfs pull)', enabled: !repo.busy, action: () => void lfsPull(repo) },
    {
      label: repo.lfsLocks === null ? 'Show Locked Files' : 'Refresh Locked Files',
      enabled: !repo.busy,
      action: async () => {
        if (!(await repo.network('Reading locked files…', async () => void (await repo.loadLfsLocks())))) return;
        if (repo.lfsLocksError) repo.notice = `Could not read the locks: ${repo.lfsLocksError}`;
      },
    },
    { label: 'Set Up Git LFS Hooks Here', enabled: !repo.busy, action: () => void repo.run(() => ipc.repoLfsInstall(repo.id), false) },
  ];
}

export function lfsMenu(repo: RepoTab, at?: { x: number; y: number }) {
  void popup(lfsMenuEntries(repo), at);
}

/** "*.psd" for a file path (or the path itself without an extension). */
export function lfsPatternFor(path: string): string {
  const name = path.split('/').pop() ?? path;
  const dot = name.lastIndexOf('.');
  return dot > 0 ? `*${name.slice(dot)}` : path;
}

/** A new branch's name problem, including (on macOS and Windows) another case of a branch. */
function branchNameProblem(repo: RepoTab, name: string): string | null {
  const names = (repo.refs?.branches ?? []).map((b) => b.name);
  return refNameProblem(name) ?? (isMac || isWindows ? refCaseClash(name, names) : null);
}

// ---- Git flow

const KIND_LABELS: Record<FlowKind, string> = { feature: 'Feature', bugfix: 'Bugfix', release: 'Release', hotfix: 'Hotfix', support: 'Support Branch' };
const KINDS: FlowKind[] = ['feature', 'bugfix', 'release', 'hotfix', 'support'];

/** The kind and name of a flow branch, if it is one. */
export function flowBranch(flow: FlowConfig | null, branch: string): { kind: FlowKind; name: string } | null {
  if (!flow) return null;
  for (const kind of KINDS) {
    const prefix = flow[kind];
    if (prefix && branch.startsWith(prefix) && branch.length > prefix.length) return { kind, name: branch.slice(prefix.length) };
  }
  return null;
}

async function flowInit(repo: RepoTab) {
  const names = branchNames(repo);
  if (!names.length) {
    repo.notice = 'Git flow needs a branch to start from: commit something first.';
    return;
  }
  const main = ['main', 'master'].find((b) => names.includes(b)) ?? names[0];
  const v = await form({
    title: 'Set Up Git Flow',
    message: 'Git flow keeps releases on a production branch and integrates work on a development branch, with feature, bugfix, release, hotfix and support branches. Settings are saved in this repository (the same ones the git-flow tools use).',
    ok: 'Set Up',
    fields: [
      { kind: 'select', key: 'main', label: 'Production branch', value: main, options: names.map((b) => ({ value: b, label: b })) },
      { kind: 'text', key: 'develop', label: 'Development branch', value: names.includes('develop') ? 'develop' : 'develop', required: true, mono: true },
      { kind: 'text', key: 'feature', label: 'Feature prefix', value: 'feature/', required: true, mono: true },
      { kind: 'text', key: 'release', label: 'Release prefix', value: 'release/', required: true, mono: true },
      { kind: 'text', key: 'hotfix', label: 'Hotfix prefix', value: 'hotfix/', required: true, mono: true },
      { kind: 'text', key: 'bugfix', label: 'Bugfix prefix', value: 'bugfix/', required: true, mono: true },
      { kind: 'text', key: 'support', label: 'Support prefix', value: 'support/', required: true, mono: true },
      { kind: 'text', key: 'versionTag', label: 'Version tag prefix', value: '', mono: true, placeholder: 'Optional, e.g. v' },
    ],
    validate: (x) => (x.main === String(x.develop).trim() ? 'The production and development branches must differ.' : refNameProblem(String(x.develop))),
  });
  if (!v) return;
  const flow: FlowConfig = {
    main: String(v.main),
    develop: String(v.develop).trim(),
    feature: String(v.feature).trim(),
    release: String(v.release).trim(),
    hotfix: String(v.hotfix).trim(),
    bugfix: String(v.bugfix).trim(),
    support: String(v.support).trim(),
    versionTag: String(v.versionTag).trim(),
  };
  const ok = await repo.run(() => ipc.repoFlowInit(repo.id, flow), true);
  if (ok) repo.notice = `Git flow is set up: develop on “${flow.develop}”, release from “${flow.main}”.`;
}

export async function flowStart(repo: RepoTab, kind: FlowKind) {
  const flow = repo.flow;
  if (!flow) return;
  const named = kind === 'feature' || kind === 'bugfix';
  if (kind === 'support') {
    // From a release's tag (newest first), or any branch or commit.
    const tags = [...(repo.refs?.tags ?? [])].reverse().map((t) => t.name);
    const v = await form({
      title: 'Start Support Branch',
      message: `A support branch maintains an old release: “${flow.support}<version>” starts from that release's tag and stays (it isn't finished).`,
      ok: 'Start',
      fields: [
        { kind: 'text', key: 'name', label: 'Version', required: true, mono: true, placeholder: '1.x' },
        { kind: 'text', key: 'base', label: 'Start from', value: tags[0] ?? flow.main, required: true, mono: true, placeholder: 'A tag, branch or commit' },
      ],
      validate: (x) => branchNameProblem(repo, `${flow.support}${String(x.name ?? '').trim()}`),
    });
    if (v) await repo.run(() => ipc.repoFlowStart(repo.id, kind, String(v.name).trim(), String(v.base).trim()), true);
    return;
  }
  const from = kind === 'hotfix' ? flow.main : flow.develop;
  const v = await form({
    title: `Start ${KIND_LABELS[kind]}`,
    message: `Creates “${flow[kind]}<name>” from “${from}” and checks it out.`,
    ok: 'Start',
    fields: [{ kind: 'text', key: 'name', label: named ? 'Name' : 'Version', required: true, mono: true, placeholder: named ? (kind === 'bugfix' ? 'crash-on-save' : 'login-page') : '1.2.0' }],
    validate: (x) => branchNameProblem(repo, `${flow[kind]}${String(x.name ?? '').trim()}`),
  });
  if (v) await repo.run(() => ipc.repoFlowStart(repo.id, kind, String(v.name).trim()), true);
}

/** The release branches in progress (a hotfix goes back into one of them, not develop). */
function openReleases(repo: RepoTab): string[] {
  const p = repo.flow?.release;
  return p ? (repo.refs?.branches ?? []).filter((b) => b.name.startsWith(p) && b.name.length > p.length).map((b) => b.name) : [];
}

/** Where finishing merges a flow branch, in words. */
export function finishTarget(flow: FlowConfig, kind: FlowKind, name: string, releases: string[]): string {
  if (kind === 'feature' || kind === 'bugfix') return `“${flow.develop}”`;
  const back =
    kind === 'hotfix' && releases.length === 1
      ? `the release in progress, “${releases[0]}” (it brings the fix to “${flow.develop}” when it is finished)`
      : kind === 'hotfix' && releases.length > 1
        ? `the most recently changed release branch (${releases.map((r) => `“${r}”`).join(', ')})`
        : `“${flow.develop}”`;
  return `“${flow.main}” (tagged ${flow.versionTag}${name}), then into ${back}`;
}

export async function flowFinish(repo: RepoTab, kind: FlowKind, name: string) {
  const flow = repo.flow;
  if (!flow) return;
  const branch = `${flow[kind]}${name}`;
  if (kind === 'support') return;
  const tagged = kind === 'release' || kind === 'hotfix';
  const into = finishTarget(flow, kind, name, openReleases(repo));
  const v = await form({
    title: `Finish ${KIND_LABELS[kind]} “${name}”`,
    message: `Merges “${branch}” into ${into}, each with a merge commit.`,
    ok: 'Finish',
    fields: [
      ...(tagged ? [{ kind: 'text' as const, key: 'message', label: 'Tag message', value: `${KIND_LABELS[kind]} ${name}` }] : []),
      { kind: 'checkbox', key: 'keep', label: `Keep the branch “${branch}”`, value: false },
    ],
  });
  if (!v) return;
  let outcome: ipc.FlowOutcome | null = null;
  await repo.run(async () => {
    outcome = await ipc.repoFlowFinish(repo.id, kind, name, tagged ? String(v.message) : null, Boolean(v.keep));
  }, true);
  const o = outcome as ipc.FlowOutcome | null;
  if (o?.kind === 'conflicts') {
    repo.view = 'changes';
    repo.notice = `The merge stopped with conflicts. Resolve them and commit; then: ${o.remaining}.`;
  }
}

/** Git flow entries for the Repository menu and the Local Branches header. */
export function flowMenuEntries(repo: RepoTab): MenuEntry[] {
  const idle = !repo.busy && !repo.operation;
  if (!repo.flow) return [{ label: 'Set Up Git Flow…', enabled: idle, action: () => void flowInit(repo) }];
  const current = repo.info.head.detached ? null : repo.info.head.branch;
  // Support branches stay: they have nothing to finish.
  const open = (repo.refs?.branches ?? []).map((b) => ({ b, f: flowBranch(repo.flow, b.name) })).filter((x) => x.f && x.f.kind !== 'support');
  return [
    { label: 'Start Feature…', enabled: idle, action: () => void flowStart(repo, 'feature') },
    { label: 'Start Bugfix…', enabled: idle, action: () => void flowStart(repo, 'bugfix') },
    { label: 'Start Release…', enabled: idle, action: () => void flowStart(repo, 'release') },
    { label: 'Start Hotfix…', enabled: idle, action: () => void flowStart(repo, 'hotfix') },
    { label: 'Start Support Branch…', enabled: idle, action: () => void flowStart(repo, 'support') },
    ...(open.length
      ? [
          'separator' as const,
          ...open.map(({ b, f }) => ({
            label: `Finish ${KIND_LABELS[f!.kind]} “${f!.name}”…${b.name === current ? ' (current)' : ''}`,
            enabled: idle,
            action: () => void flowFinish(repo, f!.kind, f!.name),
          })),
        ]
      : []),
  ];
}

/** Git flow menu (toolbar or menu command); sets it up first if needed. */
export function flowMenu(repo: RepoTab, at?: { x: number; y: number }) {
  void popup(flowMenuEntries(repo), at);
}

/** Extra branch context-menu entries for flow branches. */
export function flowBranchEntries(repo: RepoTab, b: BranchRef): MenuEntry[] {
  const f = flowBranch(repo.flow, b.name);
  if (!f || f.kind === 'support') return [];
  return [{ label: `Finish ${KIND_LABELS[f.kind]} “${f.name}”…`, enabled: !repo.busy && !repo.operation, action: () => void flowFinish(repo, f.kind, f.name) }];
}
