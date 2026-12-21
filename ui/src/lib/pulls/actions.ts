// Pull request actions: create one from a branch (pushing it first if needed), check one
// out, and open pages on GitHub.
import { accounts } from '../accounts/accounts.svelte';
import * as ipc from '../ipc';
import type { HostedRemote, PullSummary, RemoteBranch } from '../ipc';
import type { RepoTab } from '../repo/repo.svelte';
import { confirmAction } from '../ui/confirm';
import { form } from '../ui/form.svelte';
import { checkoutTarget, humanize, pullHead } from './pulls';

export const githubRemotes = (repo: RepoTab) => repo.hosted.filter((r) => r.github);

/** The account for a remote, or open the sign-in dialog for its host. */
export function needAccount(remote: HostedRemote): boolean {
  if (accounts.forHost(remote.repo.host)) return true;
  accounts.signIn = { host: remote.repo.host };
  return false;
}

export function openOnGitHub(url: string, repo?: RepoTab) {
  ipc.openUrl(url).catch((e) => repo && (repo.notice = String(e)));
}

/** Create a pull request from `branch` (the current branch by default). */
export async function createPullRequest(repo: RepoTab, branch = repo.info.head.detached ? null : repo.info.head.branch) {
  const remotes = githubRemotes(repo);
  if (!remotes.length) {
    repo.notice = 'This repository has no GitHub remote to create a pull request on.';
    return;
  }
  if (!branch || repo.info.head.unborn) {
    repo.notice = 'Check out a branch to create a pull request from it.';
    return;
  }
  let local = repo.refs?.branches.find((b) => b.name === branch);
  if (!local) return;

  // Not on GitHub yet: push it to the first GitHub remote (origin, usually).
  if (!local.upstream || local.upstreamGone) {
    const to = remotes[0].remote;
    if (!(await confirmAction(`“${branch}” is not on GitHub yet. Push it to ${to} and continue?`, 'Push'))) return;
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
  if (!githubRemotes(repo).length) {
    repo.notice = 'This repository has no GitHub remote to create a pull request on.';
    return;
  }
  await pullRequestForm(repo, { name: rb.name, upstream: rb.fullName, oid: rb.oid, upToDate: true });
}

/** The Create Pull Request dialog for a branch on the remote (`upstream`, e.g. origin/feature). */
async function pullRequestForm(repo: RepoTab, from: { name: string; upstream: string; oid: string; upToDate: boolean }) {
  const remotes = githubRemotes(repo);
  const branch = from.name;

  // Into: every branch of every GitHub remote, the main repository's default branch first.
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
    repo.notice = `${from.upstream} is not a branch on GitHub.`;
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
    current = await ipc.repoCheckoutPullRequest(repo.id, remote.remote, pull.number, head, branch, p);
  });
  if (ok && !current) {
    repo.notice = `Switched to “${branch}”. It has commits of its own, so it was not updated to the pull request's latest commits; pull or merge them when you're ready.`;
  }
  if (ok) await repo.selectHead();
}
