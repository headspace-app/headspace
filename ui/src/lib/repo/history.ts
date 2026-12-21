// History actions on commits and files: cherry-pick, revert, reset, interactive rebase,
// blame, file history and the conflict resolver.
import * as ipc from '../ipc';
import type { ResetMode } from '../ipc';
import { rebaseDialog } from '../rebase/dialog.svelte';
import { openTool } from '../tools/windows';
import { confirmDanger } from '../ui/confirm';
import { form } from '../ui/form.svelte';
import type { MenuEntry } from '../ui/menu';
import type { RepoTab } from './repo.svelte';

export interface CommitRef {
  oid: string;
  summary: string;
  parents: string[];
}

const short = (oid: string) => oid.slice(0, 7);
const quote = (c: CommitRef) => `${short(c.oid)} “${c.summary}”`;

const what = (cs: CommitRef[]) => (cs.length === 1 ? quote(cs[0]) : `${cs.length} commits`);

/** Cherry-pick commits, given newest first (as listed); they are applied oldest first. */
export async function cherryPick(repo: RepoTab, cs: CommitRef[]) {
  const merges = cs.filter((c) => c.parents.length > 1).length;
  const head = repo.info.head.detached ? 'HEAD' : `“${repo.info.head.branch}”`;
  const v = await form({
    title: 'Cherry-pick',
    message: `Apply the changes of ${what(cs)} on top of ${head}${cs.length > 1 ? ', oldest first' : ''}.${
      merges ? ` ${merges === 1 && cs.length === 1 ? 'It is a merge' : 'Merges among them'}: changes relative to the first parent are applied.` : ''
    }`,
    ok: 'Cherry-pick',
    fields: [{ kind: 'checkbox', key: 'noCommit', label: 'Only stage the changes (no commit)', value: false }],
  });
  if (!v) return;
  const noCommit = Boolean(v.noCommit);
  const oids = cs.map((c) => c.oid).reverse();
  await repo.run(() => ipc.repoCherryPick(repo.id, oids, noCommit, merges > 0), true);
  if (noCommit && !repo.notice) repo.view = 'changes';
}

/** Revert commits, given newest first: each is undone in that order. */
export async function revert(repo: RepoTab, cs: CommitRef[]) {
  const merges = cs.filter((c) => c.parents.length > 1).length;
  const v = await form({
    title: 'Revert',
    message: `Create ${cs.length === 1 ? 'a commit that undoes' : 'commits that undo'} ${what(cs)}${cs.length > 1 ? ', newest first' : ''}.${
      merges ? ` ${merges === 1 && cs.length === 1 ? 'It is a merge' : 'Merges among them'}: the changes they brought in are undone.` : ''
    }`,
    ok: 'Revert',
    fields: [{ kind: 'checkbox', key: 'noCommit', label: cs.length > 1 ? 'Only stage the changes (one commit of your own)' : 'Only stage the changes (no commit)', value: false }],
  });
  if (!v) return;
  const noCommit = Boolean(v.noCommit);
  const oids = cs.map((c) => c.oid);
  await repo.run(() => ipc.repoRevert(repo.id, oids, noCommit, merges > 0), true);
  if (noCommit && !repo.notice) repo.view = 'changes';
}

export async function reset(repo: RepoTab, c: CommitRef) {
  const what = repo.info.head.detached ? 'HEAD' : `“${repo.info.head.branch}”`;
  const v = await form({
    title: 'Reset',
    message: `Move ${what} to ${quote(c)}. Commits after it are no longer on ${what}.`,
    ok: 'Reset',
    fields: [
      {
        kind: 'select',
        key: 'mode',
        label: 'Changes',
        value: 'mixed',
        options: [
          { value: 'soft', label: 'Soft: keep them staged' },
          { value: 'mixed', label: 'Mixed: keep them in the working copy' },
          { value: 'hard', label: 'Hard: discard them, and all local changes' },
        ],
      },
    ],
  });
  if (!v) return;
  const mode = v.mode as ResetMode;
  if (mode === 'hard') {
    const ok = await confirmDanger(
      `Discard all local changes and the changes of the commits after ${short(c.oid)}? This can't be undone from Headspace.`,
      'Reset Hard',
    );
    if (!ok) return;
  }
  await repo.run(() => ipc.repoReset(repo.id, c.oid, mode), true);
}

/** Interactive rebase of the current branch, starting with commit `c` (it can be edited too). */
export async function interactiveRebase(repo: RepoTab, c: CommitRef) {
  if (repo.operation) {
    repo.notice = 'Finish or abort the operation in progress first.';
    return;
  }
  try {
    const plan = await ipc.repoRebasePlan(repo.id, c.parents[0] ?? null);
    if (plan.commits.length === 0) {
      repo.notice = 'There are no commits to rebase from here.';
      return;
    }
    rebaseDialog.current = { repo, plan };
  } catch (e) {
    repo.notice = String(e);
  }
}

/** Blame and File History for a file (at a commit, or the working copy with `rev: null`). */
export function fileEntries(repo: RepoTab, path: string, rev: string | null): MenuEntry[] {
  const fail = (e: unknown) => (repo.notice = String(e));
  return [
    { label: 'Blame', action: () => void openTool({ tool: 'blame', repoId: repo.id, path, rev }).catch(fail) },
    { label: 'File History', action: () => void openTool({ tool: 'history', repoId: repo.id, path }).catch(fail) },
  ];
}

export function openResolver(repo: RepoTab, path: string) {
  void openTool({ tool: 'merge', repoId: repo.id, path }).catch((e) => (repo.notice = String(e)));
}
