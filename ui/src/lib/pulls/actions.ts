// Pull request actions: create one from a branch (pushing it first if needed), check one
// out, merge, close and review one, and open pages on the hosting service.
import { accounts } from '../accounts/accounts.svelte';
import * as ipc from '../ipc';
import type { HostedRemote, MergeMethod, PullSummary, PullView, RemoteBranch, ReviewEvent } from '../ipc';
import type { PullsState } from './state.svelte';
import type { RepoTab } from '../repo/repo.svelte';
import { serviceName } from '../hosting';
import { confirmAction } from '../ui/confirm';
import { form } from '../ui/form.svelte';
import { checkoutTarget, humanize, pullHead } from './pulls';

/** Remotes on GitHub, GitLab or Bitbucket. */
export const hostedRemotes = (repo: RepoTab) => repo.hosted.filter((r) => r.service);

/** The service of the repository's first hosted remote, for wording ("on GitLab"). */
export const hostName = (repo: RepoTab) => serviceName(hostedRemotes(repo)[0]?.service);

/** The account for a remote, or open the sign-in dialog for its host. */
export function needAccount(remote: HostedRemote): boolean {
  if (accounts.forHost(remote.repo.host)) return true;
  accounts.signIn = { service: remote.service ?? undefined, host: remote.repo.host };
  return false;
}

/** Open a page of the hosting service in the browser. */
export function openWeb(url: string, repo?: RepoTab) {
  ipc.openUrl(url).catch((e) => repo && (repo.notice = String(e)));
}

/** Create a pull request from `branch` (the current branch by default). */
export async function createPullRequest(repo: RepoTab, branch = repo.info.head.detached ? null : repo.info.head.branch) {
  const remotes = hostedRemotes(repo);
  if (!remotes.length) {
    repo.notice = 'This repository has no remote on GitHub, GitLab or Bitbucket to create a pull request on.';
    return;
  }
  if (!branch || repo.info.head.unborn) {
    repo.notice = 'Check out a branch to create a pull request from it.';
    return;
  }
  let local = repo.refs?.branches.find((b) => b.name === branch);
  if (!local) return;

  // Not on the server yet: push it to the first hosted remote (origin, usually).
  if (!local.upstream || local.upstreamGone) {
    const to = remotes[0].remote;
    if (!(await confirmAction(`“${branch}” is not on ${serviceName(remotes[0].service)} yet. Push it to ${to} and continue?`, 'Push'))) return;
    const pushed = await repo.network(`Pushing ${branch} to ${to}…`, (p) =>
      ipc.repoPush(repo.id, { remote: to, branch, remoteBranch: branch, setUpstream: true, force: false, tags: false }, p),
    );
    if (!pushed) return;
    local = repo.refs?.branches.find((b) => b.name === branch);
    if (!local?.upstream) return;
  } else if (local.ahead > 0 && !(await confirmAction(`“${branch}” has ${local.ahead} commit(s) not pushed yet. The pull request will not include them until you push. Continue?`, 'Continue'))) {
    return;
  }
  await pullRequestForm(repo, { name: branch, upstream: local.upstream, oid: local.oid, upToDate: local.ahead + local.behind === 0 });
}

/** Create a pull request from a remote branch (`origin/feature`), as it is on the remote. */
export async function createPullRequestFrom(repo: RepoTab, rb: RemoteBranch) {
  if (!hostedRemotes(repo).length) {
    repo.notice = 'This repository has no remote on GitHub, GitLab or Bitbucket to create a pull request on.';
    return;
  }
  await pullRequestForm(repo, { name: rb.name, upstream: rb.fullName, oid: rb.oid, upToDate: true });
}

/** The Create Pull Request dialog for a branch on the remote (`upstream`, e.g. origin/feature). */
async function pullRequestForm(repo: RepoTab, from: { name: string; upstream: string; oid: string; upToDate: boolean }) {
  const remotes = hostedRemotes(repo);
  const branch = from.name;

  // Into: every branch of every hosted remote, the main repository's default branch first.
  const target0 = remotes.find((r) => r.remote === 'upstream') ?? remotes[0];
  const defaults = await ipc.repoPullRequestDefaults(repo.id, target0.remote).catch(() => null);
  const options = remotes.flatMap((r) =>
    (repo.refs?.remotes.find((x) => x.name === r.remote)?.branches ?? [])
      .filter((b) => b.name !== 'HEAD')
      .map((b) => ({ value: `${r.remote}\n${b.name}`, label: remotes.length > 1 ? `${r.remote}/${b.name}` : b.name })),
  );
  const base = defaults?.base ?? (options.some((o) => o.value === `${target0.remote}\nmain`) ? 'main' : null);
  const initial = base ? `${target0.remote}\n${base}` : options[0]?.value;
  if (!initial) {
    repo.notice = 'No remote branches to merge into. Fetch first.';
    return;
  }
  const tip = await ipc.repoCommit(repo.id, from.oid).catch(() => null);
  const v = await form({
    title: 'Create Pull Request',
    ok: 'Create Pull Request',
    fields: [
      { kind: 'info', key: 'from', label: 'From', value: from.upstream },
      { kind: 'select', key: 'into', label: 'Into', value: initial, options },
      { kind: 'text', key: 'title', label: 'Title', value: from.upToDate && tip ? tip.summary : humanize(branch), required: true },
      { kind: 'textarea', key: 'body', label: 'Description', value: tip?.body ?? '', placeholder: 'What changes, and why' },
      { kind: 'checkbox', key: 'draft', label: 'Create as draft', value: false },
    ],
  });
  if (!v) return;
  const [remoteName, baseBranch] = String(v.into).split('\n');
  const target = remotes.find((r) => r.remote === remoteName)!;
  const head = pullHead(from.upstream, remotes, target);
  if (!head) {
    repo.notice = `${from.upstream} is not a branch on ${serviceName(target.service)}, or not in a repository it can create a pull request from.`;
    return;
  }
  if (!needAccount(target)) return;
  try {
    const pull = await ipc.repoCreatePullRequest(repo.id, target.remote, {
      title: String(v.title).trim(),
      body: String(v.body),
      head,
      base: baseBranch,
      draft: Boolean(v.draft),
    });
    repo.pullToShow = { remote: target.remote, number: pull.number };
    repo.view = 'pulls';
  } catch (e) {
    repo.notice = `Could not create the pull request: ${e}`;
  }
}

/** Check out a pull request's branch (see `checkoutTarget`). */
export async function checkoutPullRequest(repo: RepoTab, remote: HostedRemote, pull: PullSummary) {
  const { head, branch } = checkoutTarget(pull, remote);
  let current = true;
  const ok = await repo.network(`Fetching pull request #${pull.number}…`, async (p) => {
    current = await ipc.repoCheckoutPullRequest(repo.id, remote.remote, pull.number, head, pull.headRepo, pull.headRef, branch, p);
  });
  if (ok && !current) {
    repo.notice = `Switched to “${branch}”. It has commits of its own, so it was not updated to the pull request's latest commits; pull or merge them when you're ready.`;
  }
  if (ok) await repo.selectHead();
}

// ---- Merging, closing and reviewing

const METHOD_LABELS: Record<MergeMethod, string> = {
  merge: 'Create a merge commit',
  squash: 'Squash and merge',
  rebase: 'Rebase and merge',
};

/** Merge a pull request on its hosting service, optionally deleting its branch there. */
export async function mergePullRequest(repo: RepoTab, remote: HostedRemote, pulls: PullsState, view: PullView) {
  const d = view.detail;
  if (!needAccount(remote)) return;
  const on = serviceName(remote.service);
  const methods = view.mergeMethods.length ? view.mergeMethods : (['merge', 'squash', 'rebase'] as MergeMethod[]);
  const sameRepo = d.headRepo?.toLowerCase() === `${remote.repo.owner}/${remote.repo.name}`.toLowerCase();
  const v = await form({
    title: `Merge Pull Request #${d.number}`,
    message: `Merge “${d.headRef}” into “${d.baseRef}” on ${on}.${d.mergeable === false ? ` ${on} reports conflicts: it will refuse until they are resolved.` : ''}`,
    ok: 'Merge',
    fields: [
      { kind: 'select', key: 'method', label: 'How', value: methods[0], options: methods.map((m) => ({ value: m, label: METHOD_LABELS[m] })) },
      { kind: 'text', key: 'title', label: 'Commit title', value: `${d.title} (#${d.number})`, placeholder: 'Not used when rebasing' },
      { kind: 'textarea', key: 'message', label: 'Commit message', value: '', placeholder: 'Optional; not used when rebasing' },
      ...(sameRepo ? [{ kind: 'checkbox' as const, key: 'delete', label: `Delete the branch “${d.headRef}” on ${on}`, value: true }] : []),
    ],
  });
  if (!v) return;
  try {
    const note = await ipc.repoMergePullRequest(
      repo.id,
      remote.remote,
      d.number,
      { method: v.method as MergeMethod, title: String(v.title), message: String(v.message), sha: d.headSha },
      sameRepo && v.delete ? d.headRef : null,
    );
    repo.notice = `Merged pull request #${d.number}. Fetch to get the merge.${note ? ` ${note}` : ''}`;
  } catch (e) {
    repo.notice = `Could not merge #${d.number}: ${e}`;
  }
  await pulls.refresh();
}

export async function setPullRequestOpen(repo: RepoTab, remote: HostedRemote, pulls: PullsState, number: number, open: boolean) {
  if (!needAccount(remote)) return;
  if (!open && !(await confirmAction(`Close pull request #${number} without merging it?`, 'Close'))) return;
  try {
    await ipc.repoSetPullRequestOpen(repo.id, remote.remote, number, open);
  } catch (e) {
    repo.notice = `Could not ${open ? 'reopen' : 'close'} #${number}: ${e}`;
  }
  await pulls.refresh();
}

export async function reviewPullRequest(repo: RepoTab, remote: HostedRemote, pulls: PullsState, number: number) {
  if (!needAccount(remote)) return;
  const v = await form({
    title: `Review Pull Request #${number}`,
    ok: 'Submit Review',
    fields: [
      {
        kind: 'select',
        key: 'event',
        label: 'Review',
        value: 'comment',
        options: [
          { value: 'comment', label: 'Comment' },
          { value: 'approve', label: 'Approve' },
          // GitLab's API can't request changes.
          ...(remote.service === 'gitlab' ? [] : [{ value: 'requestChanges', label: 'Request changes' }]),
        ],
      },
      { kind: 'textarea', key: 'body', label: 'Summary', placeholder: 'Required to comment or request changes' },
    ],
    validate: (x) => (x.event !== 'approve' && !String(x.body ?? '').trim() ? 'Write a summary for this review.' : null),
  });
  if (!v) return;
  try {
    await ipc.repoPullRequestReview(repo.id, remote.remote, number, v.event as ReviewEvent, String(v.body ?? ''));
  } catch (e) {
    repo.notice = `Could not submit the review: ${e}`;
  }
  await pulls.refresh();
}
