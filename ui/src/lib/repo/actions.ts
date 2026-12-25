// Branch, remote, tag, merge and rebase actions with their dialogs, and the context menus
// that offer them. Shared by the toolbar, sidebar, commit list and Branches view.
import { writeText } from '../clipboard';
import * as ipc from '../ipc';
import type { BranchRef, MergeMode, PullMode, RemoteBranch, RemoteRefs } from '../ipc';
import { commitUrl, siteName } from '../hosting';
import { confirmAction, confirmDanger } from '../ui/confirm';
import { form, type Field } from '../ui/form.svelte';
import { popup, type MenuEntry } from '../ui/menu';
import { createPullRequest, createPullRequestFrom, hostedRemotes, openWeb } from '../pulls/actions';
import { cherryPick, interactiveRebase, reset, revert, type CommitRef } from './history';
import { addWorktree, flowBranchEntries } from './linked';
import { isMac, isWindows } from '../platform';
import { blockedByLocalChanges, refCaseClash, refNameProblem, splitRemoteBranch } from './refs';
import type { RepoTab } from './repo.svelte';

const remotes = (repo: RepoTab): RemoteRefs[] => repo.refs?.remotes ?? [];
const current = (repo: RepoTab) => (repo.info.head.detached ? null : repo.info.head.branch);
const allRemoteBranches = (repo: RepoTab) => remotes(repo).flatMap((r) => r.branches.map((b) => b.fullName));
const nameCheck = (key: string) => (v: Record<string, unknown>) => refNameProblem(String(v[key] ?? ''));
/** The name check plus, on a disk that ignores case, names only case tells apart. */
const refCheck = (key: string, existing: () => string[], except?: string) => (v: Record<string, unknown>) =>
  refNameProblem(String(v[key] ?? '')) ?? (isMac || isWindows ? refCaseClash(String(v[key] ?? ''), existing(), except) : null);
const branchList = (repo: RepoTab) => () => (repo.refs?.branches ?? []).map((b) => b.name);
const tagList = (repo: RepoTab) => () => (repo.refs?.tags ?? []).map((t) => t.name);

function needRemote(repo: RepoTab): boolean {
  if (remotes(repo).length) return true;
  repo.notice = 'This repository has no remotes. Add one with “Add Remote…” in the sidebar.';
  return false;
}

function needBranch(repo: RepoTab, what: string): string | null {
  const b = current(repo);
  if (!b || repo.info.head.unborn) repo.notice = `Check out a branch to ${what}.`;
  return b && !repo.info.head.unborn ? b : null;
}

// ---- Network

export async function fetchDialog(repo: RepoTab) {
  if (!needRemote(repo)) return;
  const rs = remotes(repo);
  const v = await form({
    title: 'Fetch',
    ok: 'Fetch',
    fields: [
      {
        kind: 'select',
        key: 'remote',
        label: 'From',
        value: rs.length > 1 ? '*' : rs[0].name,
        options: [...(rs.length > 1 ? [{ value: '*', label: 'All remotes' }] : []), ...rs.map((r) => ({ value: r.name, label: r.name }))],
      },
      { kind: 'checkbox', key: 'prune', label: 'Remove branches deleted on the remote', value: true },
      { kind: 'checkbox', key: 'tags', label: 'Fetch all tags', value: false },
    ],
  });
  if (!v) return;
  await fetchRemote(repo, v.remote === '*' ? null : String(v.remote), Boolean(v.prune), Boolean(v.tags));
}

export function fetchRemote(repo: RepoTab, remote: string | null, prune = true, tags = false) {
  return repo.network(`Fetching ${remote ?? 'all remotes'}…`, (p) => ipc.repoFetch(repo.id, remote, prune, tags, p));
}

export async function pullDialog(repo: RepoTab, preset?: string) {
  const branch = needBranch(repo, 'pull into');
  if (!branch || !needRemote(repo)) return;
  const options = allRemoteBranches(repo);
  const upstream = preset ?? repo.info.head.upstream;
  const fallback = `${remotes(repo)[0].name}/${branch}`;
  const from = upstream ?? (options.includes(fallback) ? fallback : (options[0] ?? ''));
  if (!from) {
    repo.notice = 'The remote has no branches yet. Fetch first, or push this branch.';
    return;
  }
  const v = await form({
    title: 'Pull',
    ok: 'Pull',
    fields: [
      { kind: 'info', key: 'into', label: 'Into', value: branch },
      { kind: 'select', key: 'from', label: 'From', value: from, options: options.map((o) => ({ value: o, label: o })) },
      {
        kind: 'select',
        key: 'mode',
        label: 'How',
        value: 'merge',
        options: [
          { value: 'merge', label: 'Merge (fast-forward when possible)' },
          { value: 'rebase', label: 'Rebase your commits on top' },
          { value: 'fastForwardOnly', label: 'Fast-forward only' },
        ],
      },
      { kind: 'checkbox', key: 'autostash', label: 'Stash local changes and reapply them', value: true },
    ],
  });
  if (!v) return;
  const source = splitRemoteBranch(String(v.from), remotes(repo));
  await repo.network(`Pulling ${v.from}…`, (p) => ipc.repoPull(repo.id, source, v.mode as PullMode, Boolean(v.autostash), p));
}

/** Push `name`; `to` presets the remote branch (e.g. a branch dropped onto origin/x). */
export async function pushDialog(repo: RepoTab, name = current(repo), to?: { remote: string; branch: string }) {
  if (!name || repo.info.head.unborn) {
    repo.notice = 'Check out a branch with commits to push.';
    return;
  }
  if (!needRemote(repo)) return;
  const b = repo.refs?.branches.find((x) => x.name === name);
  const up = to ?? (b?.upstream ? splitRemoteBranch(b.upstream, remotes(repo)) : null);
  const v = await form({
    title: 'Push',
    ok: 'Push',
    fields: [
      { kind: 'info', key: 'branch', label: 'Branch', value: name },
      {
        kind: 'select',
        key: 'remote',
        label: 'To remote',
        value: up?.remote ?? remotes(repo)[0].name,
        options: remotes(repo).map((r) => ({ value: r.name, label: r.url ? `${r.name} — ${r.url}` : r.name })),
      },
      { kind: 'text', key: 'remoteBranch', label: 'As branch', value: up?.branch ?? name, required: true, mono: true },
      { kind: 'checkbox', key: 'setUpstream', label: 'Track the remote branch', value: !b?.upstream || (!!to && b.upstream !== `${to.remote}/${to.branch}`) },
      { kind: 'checkbox', key: 'tags', label: 'Push tags on these commits', value: false },
      {
        kind: 'checkbox',
        key: 'force',
        label: 'Force push',
        value: false,
        hint: 'Replaces the remote branch, but only if nobody pushed to it since you last fetched.',
      },
    ],
    validate: nameCheck('remoteBranch'),
  });
  if (!v) return;
  if (v.force && !(await confirmDanger(`Force push “${name}” to ${v.remote}/${v.remoteBranch}? Commits on the remote that are not in your branch will be lost.`, 'Force Push')))
    return;
  await repo.network(`Pushing ${name} to ${v.remote}…`, (p) =>
    ipc.repoPush(
      repo.id,
      {
        remote: String(v.remote),
        branch: name,
        remoteBranch: String(v.remoteBranch).trim(),
        setUpstream: Boolean(v.setUpstream),
        force: Boolean(v.force),
        tags: Boolean(v.tags),
      },
      p,
    ),
  );
}

/** Pull the current branch from its upstream, then push it if it has commits to send. */
export async function sync(repo: RepoTab) {
  const branch = needBranch(repo, 'sync');
  if (!branch) return;
  const upstream = repo.info.head.upstream;
  if (!upstream) return pushDialog(repo);
  const source = splitRemoteBranch(upstream, remotes(repo));
  if (!source) return pushDialog(repo);
  const pulled = await repo.network(`Pulling ${upstream}…`, (p) => ipc.repoPull(repo.id, source, 'merge', true, p));
  if (!pulled || repo.operation) return;
  if (repo.info.head.ahead > 0) {
    await repo.network(`Pushing ${branch}…`, (p) =>
      ipc.repoPush(repo.id, { remote: source.remote, branch, remoteBranch: source.branch, setUpstream: false, force: false, tags: false }, p),
    );
  }
}

// ---- Checking out

/** Switch to a local branch; if local changes are in the way, offer to carry them over. */
export async function checkout(repo: RepoTab, name: string) {
  if (repo.busy) return;
  try {
    await repo.run(() => ipc.repoSwitchBranch(repo.id, name), true, true);
  } catch (e) {
    const msg = String(e);
    if (!blockedByLocalChanges(msg)) {
      repo.notice = msg;
      return;
    }
    const ok = await confirmAction(
      `Your local changes would be overwritten by checking out “${name}”.\n\nStash them, switch, and reapply them on “${name}”?`,
      'Stash and Switch',
    );
    if (ok) await repo.run(() => ipc.repoSwitchStashing(repo.id, name), true);
  }
}

/** Check out a remote branch: switch to the local branch tracking it, or create one. */
export async function checkoutRemote(repo: RepoTab, rb: RemoteBranch) {
  const tracking = repo.refs?.branches.find((b) => b.upstream === rb.fullName);
  if (tracking) return checkout(repo, tracking.name);
  const taken = new Set(repo.refs?.branches.map((b) => b.name));
  const v = await form({
    title: 'Check Out Remote Branch',
    ok: 'Check Out',
    fields: [
      { kind: 'info', key: 'remote', label: 'Remote branch', value: rb.fullName },
      { kind: 'text', key: 'name', label: 'Local branch name', value: rb.name, required: true, mono: true },
    ],
    validate: (x) => refCheck('name', branchList(repo))(x) ?? (taken.has(String(x.name).trim()) ? 'A local branch with that name exists.' : null),
  });
  if (v) await repo.run(() => ipc.repoCreateBranch(repo.id, String(v.name), rb.fullName, true), true);
}

export async function checkoutDetached(repo: RepoTab, rev: string, label: string) {
  const ok = await confirmAction(
    `Check out ${label} without a branch?\n\nYou can look around and make commits, but they belong to no branch until you create one.`,
    'Check Out',
  );
  if (ok) await repo.run(() => ipc.repoSwitchDetached(repo.id, rev), true);
}

// ---- Branches

export async function newBranch(repo: RepoTab, start?: { rev: string; label: string }) {
  const v = await form({
    title: 'New Branch',
    ok: 'Create Branch',
    fields: [
      { kind: 'text', key: 'name', label: 'Name', required: true, mono: true, placeholder: 'feature/my-change' },
      { kind: 'info', key: 'start', label: 'Starts at', value: start?.label ?? current(repo) ?? 'HEAD' },
      { kind: 'checkbox', key: 'checkout', label: 'Check out the new branch', value: true },
    ],
    validate: refCheck('name', branchList(repo)),
  });
  if (v) await repo.run(() => ipc.repoCreateBranch(repo.id, String(v.name), start?.rev ?? null, Boolean(v.checkout)), true);
}

export async function renameBranch(repo: RepoTab, name: string) {
  const v = await form({
    title: 'Rename Branch',
    ok: 'Rename',
    fields: [{ kind: 'text', key: 'name', label: 'New name', value: name, required: true, mono: true }],
    validate: refCheck('name', branchList(repo), name),
  });
  const to = String(v?.name ?? '').trim();
  if (!v || to === name) return;
  if (await repo.run(() => ipc.repoRenameBranch(repo.id, name, to), true)) await repo.renamedRef(`refs/heads/${name}`, `refs/heads/${to}`);
}

export async function deleteBranch(repo: RepoTab, b: BranchRef) {
  if (b.isHead) {
    repo.notice = 'The checked-out branch cannot be deleted. Check out another branch first.';
    return;
  }
  const up = b.upstream && !b.upstreamGone ? splitRemoteBranch(b.upstream, remotes(repo)) : null;
  const fields: Field[] = up
    ? [{ kind: 'checkbox', key: 'remote', label: `Also delete ${b.upstream} on the remote`, value: false }]
    : [];
  const v = await form({ title: 'Delete Branch', message: `Delete the branch “${b.name}”?`, ok: 'Delete', danger: true, fields });
  if (!v) return;
  try {
    await repo.run(() => ipc.repoDeleteBranch(repo.id, b.name, false), true, true);
  } catch (e) {
    const msg = String(e);
    if (!/not fully merged/.test(msg)) {
      repo.notice = msg;
      return;
    }
    const force = await confirmDanger(
      `“${b.name}” has commits that are not merged anywhere. Deleting it may lose them.\n\nDelete it anyway?`,
      'Delete Anyway',
    );
    if (!force || !(await repo.run(() => ipc.repoDeleteBranch(repo.id, b.name, true), true))) return;
  }
  await repo.forgetRef(`refs/heads/${b.name}`);
  if (v.remote && up) {
    await repo.network(`Deleting ${b.upstream}…`, (p) => ipc.repoPushRefs(repo.id, up.remote, [`refs/heads/${up.branch}`], true, p));
  }
}

export async function deleteRemoteBranch(repo: RepoTab, rb: RemoteBranch) {
  const s = splitRemoteBranch(rb.fullName, remotes(repo));
  if (!s) return;
  if (!(await confirmDanger(`Delete the branch “${s.branch}” on ${s.remote}? Everyone using that remote loses it.`, 'Delete')))
    return;
  const ok = await repo.network(`Deleting ${rb.fullName}…`, (p) => ipc.repoPushRefs(repo.id, s.remote, [`refs/heads/${s.branch}`], true, p));
  if (ok) await repo.forgetRef(`refs/remotes/${rb.fullName}`);
}

/** Fast-forward a local branch to a remote branch (its upstream, usually), checked out or not. */
export async function fastForward(repo: RepoTab, branch: string, onto: string) {
  await repo.run(() => ipc.repoFastForwardBranch(repo.id, branch, onto), true);
}

export async function setUpstream(repo: RepoTab, b: BranchRef) {
  const options = allRemoteBranches(repo);
  const v = await form({
    title: 'Set Upstream',
    message: `Which remote branch should “${b.name}” pull from and push to?`,
    ok: 'Save',
    fields: [
      {
        kind: 'select',
        key: 'upstream',
        label: 'Upstream',
        value: b.upstream ?? '',
        options: [{ value: '', label: 'None' }, ...options.map((o) => ({ value: o, label: o }))],
      },
    ],
  });
  if (v) await repo.run(() => ipc.repoSetUpstream(repo.id, b.name, String(v.upstream) || null), true);
}

// ---- Merge and rebase

export async function merge(repo: RepoTab, rev: string, label: string) {
  const into = needBranch(repo, 'merge into');
  if (!into) return;
  const v = await form({
    title: 'Merge',
    message: `Merge “${label}” into “${into}”.`,
    ok: 'Merge',
    fields: [
      {
        kind: 'select',
        key: 'mode',
        label: 'How',
        value: 'default',
        options: [
          { value: 'default', label: 'Fast-forward when possible, otherwise a merge commit' },
          { value: 'noFastForward', label: 'Always create a merge commit' },
          { value: 'fastForwardOnly', label: 'Fast-forward only' },
          { value: 'squash', label: 'Squash into staged changes (no commit)' },
        ],
      },
    ],
  });
  if (!v) return;
  const mode = v.mode as MergeMode;
  await repo.run(() => ipc.repoMerge(repo.id, rev, mode), true);
  if (mode === 'squash' && !repo.notice) repo.view = 'changes';
}

export async function rebase(repo: RepoTab, onto: string, label: string) {
  const branch = needBranch(repo, 'rebase');
  if (!branch) return;
  const v = await form({
    title: 'Rebase',
    message: `Rebase “${branch}” onto “${label}”? The commits on “${branch}” that are not in “${label}” are replayed on top of it, which rewrites them.`,
    ok: 'Rebase',
    fields: [
      { kind: 'checkbox', key: 'autostash', label: 'Stash local changes and reapply them', value: true },
      {
        kind: 'checkbox',
        key: 'keepMerges',
        label: 'Keep merge commits',
        value: false,
        hint: 'Recreates the merges on the branch instead of flattening them into a line of commits.',
      },
    ],
  });
  if (v) await repo.run(() => ipc.repoRebase(repo.id, onto, Boolean(v.autostash), Boolean(v.keepMerges)), true);
}

// ---- Tags

export async function newTag(repo: RepoTab, target: string, label: string) {
  const rs = remotes(repo);
  const v = await form({
    title: 'New Tag',
    ok: 'Create Tag',
    fields: [
      { kind: 'text', key: 'name', label: 'Name', required: true, mono: true, placeholder: 'v1.0.0' },
      { kind: 'info', key: 'at', label: 'At', value: label },
      { kind: 'textarea', key: 'message', label: 'Message (makes an annotated tag)', placeholder: 'Optional' },
      ...(rs.length ? [{ kind: 'checkbox' as const, key: 'push', label: `Push to ${rs[0].name}`, value: false }] : []),
    ],
    validate: refCheck('name', tagList(repo)),
  });
  if (!v) return;
  const name = String(v.name).trim();
  const ok = await repo.run(() => ipc.repoCreateTag(repo.id, name, target, String(v.message ?? '') || null), true);
  if (ok && v.push) await repo.network(`Pushing ${name}…`, (p) => ipc.repoPushRefs(repo.id, rs[0].name, [`refs/tags/${name}`], false, p));
}

export async function pushTag(repo: RepoTab, name: string) {
  if (!needRemote(repo)) return;
  const v = await form({
    title: 'Push Tag',
    ok: 'Push',
    fields: [
      { kind: 'info', key: 'tag', label: 'Tag', value: name },
      { kind: 'select', key: 'remote', label: 'To remote', value: remotes(repo)[0].name, options: remotes(repo).map((r) => ({ value: r.name, label: r.name })) },
    ],
  });
  if (v) await repo.network(`Pushing ${name}…`, (p) => ipc.repoPushRefs(repo.id, String(v.remote), [`refs/tags/${name}`], false, p));
}

export async function deleteTag(repo: RepoTab, name: string) {
  const rs = remotes(repo);
  const v = await form({
    title: 'Delete Tag',
    message: `Delete the tag “${name}”?`,
    ok: 'Delete',
    danger: true,
    fields: rs.length
      ? [
          {
            kind: 'select',
            key: 'remote',
            label: 'Also on a remote',
            value: '',
            options: [{ value: '', label: 'No, only here' }, ...rs.map((r) => ({ value: r.name, label: `Yes, also delete it on ${r.name}` }))],
          },
        ]
      : [],
  });
  if (!v) return;
  const ok = await repo.run(() => ipc.repoDeleteTag(repo.id, name), true);
  if (ok && v.remote) {
    const remote = String(v.remote);
    await repo.network(`Deleting ${name} on ${remote}…`, (p) => ipc.repoPushRefs(repo.id, remote, [`refs/tags/${name}`], true, p));
  }
}

// ---- Remotes

export async function addRemote(repo: RepoTab) {
  const v = await form({
    title: 'Add Remote',
    ok: 'Add Remote',
    fields: [
      { kind: 'text', key: 'name', label: 'Name', value: remotes(repo).length ? '' : 'origin', required: true, mono: true },
      { kind: 'text', key: 'url', label: 'URL', required: true, mono: true, placeholder: 'https://github.com/owner/repo.git' },
      { kind: 'checkbox', key: 'fetch', label: 'Fetch it now', value: true },
    ],
    validate: nameCheck('name'),
  });
  if (!v) return;
  const name = String(v.name).trim();
  const ok = await repo.run(() => ipc.repoAddRemote(repo.id, name, String(v.url)), true);
  if (ok && v.fetch) await fetchRemote(repo, name);
}

export async function editRemote(repo: RepoTab, r: RemoteRefs) {
  const v = await form({
    title: 'Edit Remote',
    ok: 'Save',
    fields: [
      { kind: 'text', key: 'name', label: 'Name', value: r.name, required: true, mono: true },
      { kind: 'text', key: 'url', label: 'URL', value: r.url ?? '', required: true, mono: true },
    ],
    validate: nameCheck('name'),
  });
  if (v) await repo.run(() => ipc.repoEditRemote(repo.id, r.name, String(v.name), String(v.url)), true);
}

export async function removeRemote(repo: RepoTab, r: RemoteRefs) {
  if (await confirmDanger(`Remove the remote “${r.name}”? Its remote branches disappear from this repository; nothing changes on the server.`, 'Remove'))
    await repo.run(() => ipc.repoRemoveRemote(repo.id, r.name), true);
}

export function openTerminal(repo: RepoTab) {
  ipc.repoOpenTerminal(repo.id).catch((e) => (repo.notice = String(e)));
}

// ---- Context menus

/** Merge/rebase entries for any revision, relative to the current branch. */
function integrate(repo: RepoTab, rev: string, label: string, isCurrent: boolean): MenuEntry[] {
  const cur = current(repo);
  const enabled = !!cur && !isCurrent && !repo.busy && !repo.operation;
  return [
    { label: cur ? `Merge “${label}” into “${cur}”…` : 'Merge into Current Branch…', enabled, action: () => void merge(repo, rev, label) },
    { label: cur ? `Rebase “${cur}” onto “${label}”…` : 'Rebase Current Branch…', enabled, action: () => void rebase(repo, rev, label) },
  ];
}

/** Pin and hide-in-graph entries, shared by local and remote branches. */
function viewEntries(repo: RepoTab, ref: string): MenuEntry[] {
  return [
    { label: repo.isPinned(ref) ? 'Unpin' : 'Pin to Top', action: () => void repo.togglePinned(ref) },
    { label: repo.isHidden(ref) ? 'Show in Graph' : 'Hide in Graph', action: () => void repo.toggleHidden(ref) },
  ];
}

/** The hosted remote a pull request from `remote` would go to (`origin` usually). */
function pullRequestLabel(repo: RepoTab, remote?: string) {
  const gh = hostedRemotes(repo);
  const on = gh.find((r) => r.remote === remote) ?? gh[0];
  return on ? `Create Pull Request on “${on.remote}”…` : null;
}

/** "Show Pull Request #12" at the top of a branch menu, when the branch has an open one. */
function openPullEntry(repo: RepoTab, open: { remote: string; pull: { number: number } } | null): MenuEntry[] {
  if (!open) return [];
  const { remote, pull } = open;
  return [
    {
      label: `Show Pull Request #${pull.number}`,
      action: () => {
        repo.pullToShow = { remote, number: pull.number };
        repo.view = 'pulls';
      },
    },
    'separator',
  ];
}

/** A local branch's menu: right-click, or the ⋯ button shown on hover (`at`). */
export function branchMenu(repo: RepoTab, b: BranchRef, at?: { x: number; y: number }) {
  const idle = !repo.busy;
  const upstream = b.upstream && !b.upstreamGone ? b.upstream : null;
  const inWorktree = repo.refs?.worktrees.some((w) => w.branch === b.name);
  const pr = pullRequestLabel(repo, upstream ? splitRemoteBranch(upstream, remotes(repo))?.remote : undefined);
  const open = repo.pullFor(upstream);
  void popup(
    [
      ...openPullEntry(repo, open),
      { label: `Check Out “${b.name}”`, enabled: idle && !b.isHead, action: () => void checkout(repo, b.name) },
      ...(!b.isHead && !inWorktree ? [{ label: `Check Out “${b.name}” in New Worktree…`, enabled: idle, action: () => void addWorktree(repo, b.name) }] : []),
      { label: 'Show in Commits', action: () => void repo.selectOid(b.oid) },
      'separator',
      ...(upstream
        ? [
            {
              label: `Fast-Forward to “${upstream}”`,
              enabled: idle && b.behind > 0 && b.ahead === 0,
              action: () => void fastForward(repo, b.name, upstream),
            },
            ...(b.isHead ? [{ label: `Pull “${upstream}”…`, enabled: idle, action: () => void pullDialog(repo, upstream) }] : []),
          ]
        : b.isHead
          ? [{ label: 'Pull…', enabled: idle, action: () => void pullDialog(repo) }]
          : []),
      { label: `Push “${b.name}”…`, enabled: idle, action: () => void pushDialog(repo, b.name) },
      { label: 'Set Upstream…', enabled: idle, action: () => void setUpstream(repo, b) },
      ...(pr && !open ? [{ label: pr, enabled: idle, action: () => void createPullRequest(repo, b.name) }] : []),
      ...integrate(repo, b.name, b.name, b.isHead),
      'separator',
      ...flowBranchEntries(repo, b),
      { label: `New Branch from “${b.name}”…`, enabled: idle, action: () => void newBranch(repo, { rev: b.name, label: b.name }) },
      { label: `New Tag at “${b.name}”…`, enabled: idle, action: () => void newTag(repo, b.oid, b.name) },
      { label: 'Rename…', enabled: idle, action: () => void renameBranch(repo, b.name) },
      'separator',
      ...viewEntries(repo, `refs/heads/${b.name}`),
      { label: 'Copy Branch Name', action: () => void writeText(b.name) },
      'separator',
      { label: 'Delete…', enabled: idle && !b.isHead, action: () => void deleteBranch(repo, b) },
    ],
    at,
  );
}

/** A remote branch's menu (origin/main): right-click, or the ⋯ button shown on hover. */
export function remoteBranchMenu(repo: RepoTab, rb: RemoteBranch, at?: { x: number; y: number }) {
  const idle = !repo.busy;
  const cur = current(repo);
  const tracking = repo.refs?.branches.find((b) => b.upstream === rb.fullName);
  const remote = splitRemoteBranch(rb.fullName, remotes(repo))?.remote;
  const pr = pullRequestLabel(repo, remote);
  const busyElsewhere = tracking && (tracking.isHead || repo.refs?.worktrees.some((w) => w.branch === tracking.name));
  const open = repo.pullFor(rb.fullName);
  void popup(
    [
      ...openPullEntry(repo, open),
      { label: `Check Out “${rb.fullName}”…`, enabled: idle, action: () => void checkoutRemote(repo, rb) },
      ...(!busyElsewhere ? [{ label: `Check Out “${rb.fullName}” in New Worktree…`, enabled: idle, action: () => void addWorktree(repo, tracking?.name, rb) }] : []),
      { label: 'Show in Commits', action: () => void repo.selectOid(rb.oid) },
      'separator',
      ...(tracking
        ? [
            {
              label: `Fast-Forward “${tracking.name}” to “${rb.fullName}”`,
              enabled: idle && tracking.behind > 0 && tracking.ahead === 0,
              action: () => void fastForward(repo, tracking.name, rb.fullName),
            },
          ]
        : []),
      ...(cur ? [{ label: `Pull “${rb.fullName}” into “${cur}”…`, enabled: idle && !repo.operation, action: () => void pullDialog(repo, rb.fullName) }] : []),
      ...(pr && !open ? [{ label: pr, enabled: idle, action: () => void createPullRequestFrom(repo, rb) }] : []),
      ...integrate(repo, rb.fullName, rb.fullName, false),
      'separator',
      { label: `New Branch from “${rb.fullName}”…`, enabled: idle, action: () => void newBranch(repo, { rev: rb.fullName, label: rb.fullName }) },
      { label: `New Tag at “${rb.fullName}”…`, enabled: idle, action: () => void newTag(repo, rb.oid, rb.fullName) },
      'separator',
      ...viewEntries(repo, `refs/remotes/${rb.fullName}`),
      { label: 'Copy Branch Name', action: () => void writeText(rb.fullName) },
      'separator',
      { label: `Delete “${rb.fullName}”…`, enabled: idle, action: () => void deleteRemoteBranch(repo, rb) },
    ],
    at,
  );
}

/** A branch being dragged, or the one it's dropped on. */
export type DragBranch = { kind: 'local'; branch: BranchRef } | { kind: 'remote'; branch: RemoteBranch };

const dragName = (d: DragBranch) => (d.kind === 'local' ? d.branch.name : d.branch.fullName);

/** What dropping one branch onto another can do; empty when nothing fits. */
export function dropEntries(repo: RepoTab, src: DragBranch, dst: DragBranch): MenuEntry[] {
  const s = dragName(src);
  const d = dragName(dst);
  const idle = !repo.busy && !repo.operation;
  const out: MenuEntry[] = [];
  if (dst.kind === 'local' && dst.branch.isHead) {
    out.push(
      { label: `Merge “${s}” into “${d}”…`, enabled: idle, action: () => void merge(repo, s, s) },
      { label: `Rebase “${d}” onto “${s}”…`, enabled: idle, action: () => void rebase(repo, s, s) },
    );
  } else if (src.kind === 'local' && src.branch.isHead) {
    out.push(
      { label: `Rebase “${s}” onto “${d}”…`, enabled: idle, action: () => void rebase(repo, d, d) },
      { label: `Merge “${d}” into “${s}”…`, enabled: idle, action: () => void merge(repo, d, d) },
    );
  }
  if (dst.kind === 'local' && !dst.branch.isHead) {
    const name = dst.branch.name;
    out.push({ label: `Fast-Forward “${d}” to “${s}”`, enabled: idle, action: () => void fastForward(repo, name, s) });
  }
  if (src.kind === 'local' && dst.kind === 'remote') {
    const to = splitRemoteBranch(dst.branch.fullName, remotes(repo));
    const name = src.branch.name;
    if (to) out.push({ label: `Push “${s}” to “${d}”…`, enabled: !repo.busy, action: () => void pushDialog(repo, name, to) });
  }
  return out;
}

export function tagMenu(repo: RepoTab, name: string, oid: string, at?: { x: number; y: number }) {
  const idle = !repo.busy;
  void popup([
    { label: `Check Out “${name}”…`, enabled: idle, action: () => void checkoutDetached(repo, `refs/tags/${name}`, `the tag “${name}”`) },
    ...integrate(repo, `refs/tags/${name}`, name, false),
    'separator',
    { label: `New Branch from “${name}”…`, enabled: idle, action: () => void newBranch(repo, { rev: `refs/tags/${name}`, label: name }) },
    { label: 'Push to Remote…', enabled: idle, action: () => void pushTag(repo, name) },
    { label: 'Delete…', enabled: idle, action: () => void deleteTag(repo, name) },
    'separator',
    { label: 'Copy Tag Name', action: () => void writeText(name) },
    { label: 'Copy Commit SHA', action: () => void writeText(oid) },
  ], at);
}

export function remoteMenu(repo: RepoTab, r: RemoteRefs) {
  const idle = !repo.busy;
  const hosted = repo.hosted.find((h) => h.remote === r.name);
  void popup([
    { label: `Fetch “${r.name}”`, enabled: idle, action: () => void fetchRemote(repo, r.name) },
    'separator',
    { label: 'Edit Remote…', enabled: idle, action: () => void editRemote(repo, r) },
    { label: 'Remove Remote…', enabled: idle, action: () => void removeRemote(repo, r) },
    { label: 'Add Remote…', enabled: idle, action: () => void addRemote(repo) },
    'separator',
    ...(hosted ? [{ label: `Open on ${siteName(hosted)}`, action: () => openWeb(hosted.webUrl, repo) }] : []),
    { label: 'Copy URL', enabled: !!r.url, action: () => void writeText(r.url ?? '') },
  ]);
}

/** The menu for several selected commits, newest first. */
export function commitsMenu(repo: RepoTab, cs: CommitRef[]) {
  const free = !repo.busy && !repo.operation && !repo.info.head.unborn;
  const head = repo.info.head.oid;
  void popup([
    { label: `Cherry-pick ${cs.length} Commits…`, enabled: free && !cs.some((c) => c.oid === head), action: () => void cherryPick(repo, cs) },
    { label: `Revert ${cs.length} Commits…`, enabled: free, action: () => void revert(repo, cs) },
    'separator',
    { label: 'Copy SHAs', action: () => void writeText(cs.map((c) => c.oid).join('\n')) },
    { label: 'Copy Subjects', action: () => void writeText(cs.map((c) => c.summary).join('\n')) },
  ]);
}

export function commitMenu(repo: RepoTab, c: CommitRef) {
  const { oid, summary } = c;
  const idle = !repo.busy;
  const free = idle && !repo.operation;
  const short = oid.slice(0, 7);
  const web = repo.hosted[0];
  const isHead = oid === repo.info.head.oid;
  const onBranch = !repo.info.head.detached && !repo.info.head.unborn;
  const target = repo.info.head.detached ? 'HEAD' : `“${repo.info.head.branch}”`;
  void popup([
    { label: `Check Out ${short}…`, enabled: idle, action: () => void checkoutDetached(repo, oid, `commit ${short}`) },
    ...integrate(repo, oid, short, isHead),
    'separator',
    { label: `Cherry-pick ${short}…`, enabled: free && !isHead && !repo.info.head.unborn, action: () => void cherryPick(repo, [c]) },
    { label: `Revert ${short}…`, enabled: free && !repo.info.head.unborn, action: () => void revert(repo, [c]) },
    { label: `Reset ${target} to Here…`, enabled: free && !isHead && !repo.info.head.unborn, action: () => void reset(repo, c) },
    {
      label: `Interactive Rebase from ${short}…`,
      enabled: free && onBranch && c.parents.length <= 1,
      action: () => void interactiveRebase(repo, c),
    },
    'separator',
    { label: 'New Branch Here…', enabled: idle, action: () => void newBranch(repo, { rev: oid, label: `${short} ${summary}` }) },
    { label: 'New Tag Here…', enabled: idle, action: () => void newTag(repo, oid, `${short} ${summary}`) },
    'separator',
    ...(web ? [{ label: `Open on ${siteName(web)}`, action: () => openWeb(commitUrl(web.webUrl, oid, web.service), repo) }] : []),
    { label: 'Copy SHA', action: () => void writeText(oid) },
    { label: 'Copy Subject', action: () => void writeText(summary) },
  ]);
}
