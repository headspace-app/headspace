// Pull request helpers: which local branch a pull request checks out to, the head to create
// one from, summaries of checks and reviews, and links in commit messages.
import type { Check, HostedRemote, PullSummary, Review } from '../ipc';

const fullName = (r: HostedRemote) => `${r.repo.owner}/${r.repo.name}`.toLowerCase();
const sameRepo = (a: HostedRemote, b: HostedRemote) => a.repo.host === b.repo.host && fullName(a) === fullName(b);

/**
 * Where checking out a pull request goes: its own branch name, tracking the remote branch,
 * when it comes from the same repository; `pr-<number>` from a fork (or a deleted one).
 */
export function checkoutTarget(pull: PullSummary, remote: HostedRemote): { head: string | null; branch: string } {
  if (pull.headRepo && pull.headRepo.toLowerCase() === fullName(remote)) return { head: pull.headRef, branch: pull.headRef };
  return { head: null, branch: `pr-${pull.number}` };
}

/**
 * The `head` GitHub wants for a branch pushed as `upstream` (`origin/feature`) when the pull
 * request goes to `target`: the branch name in the same repository, `owner:branch` from a
 * fork. Null when the branch isn't on a GitHub remote.
 */
export function pullHead(upstream: string | null, remotes: HostedRemote[], target: HostedRemote): string | null {
  if (!upstream) return null;
  const from = remotes
    .filter((r) => upstream.startsWith(`${r.remote}/`))
    .sort((a, b) => b.remote.length - a.remote.length)[0];
  if (!from) return null;
  const branch = upstream.slice(from.remote.length + 1);
  if (sameRepo(from, target)) return branch;
  return from.repo.host === target.repo.host ? `${from.repo.owner}:${branch}` : null;
}

/** `feature/login-page` → `Feature/login page`, GitHub's default title for a branch. */
export function humanize(branch: string): string {
  const s = branch.replace(/[-_]+/g, ' ').trim();
  return s ? s[0].toUpperCase() + s.slice(1) : branch;
}

export type Overall = 'success' | 'failure' | 'pending' | 'none';

export function checksSummary(checks: Check[]): { state: Overall; text: string } {
  const count = (s: Check['state'][]) => checks.filter((c) => s.includes(c.state)).length;
  const failing = count(['failure']);
  const pending = count(['pending']);
  const passing = count(['success', 'neutral', 'skipped']);
  const parts = [failing && `${failing} failing`, pending && `${pending} pending`, passing && `${passing} passed`].filter(Boolean);
  return {
    state: !checks.length ? 'none' : failing ? 'failure' : pending ? 'pending' : 'success',
    text: parts.length ? parts.join(', ') : 'No checks',
  };
}

export function reviewSummary(reviews: Review[]): { approved: string[]; changes: string[]; commented: string[] } {
  const by = (s: Review['state']) => reviews.filter((r) => r.state === s).map((r) => r.author);
  return { approved: by('APPROVED'), changes: by('CHANGES_REQUESTED'), commented: by('COMMENTED') };
}

/** Review comments grouped into their threads, threads in the order they started. */
export function groupThreads<C extends { thread: string }>(comments: C[]): C[][] {
  const by = new Map<string, C[]>();
  for (const c of comments) {
    const t = by.get(c.thread);
    if (t) t.push(c);
    else by.set(c.thread, [c]);
  }
  return [...by.values()];
}

export type Segment = { text: string; url?: string };

const LINK = /(https?:\/\/[^\s<>"']+)|(^|[\s(\[])#(\d+)\b/g;

/**
 * Text split into plain parts and links: web URLs, and `#123` as that issue under `issues`
 * (`…/issues`; GitHub sends issue links for pull requests to the pull request).
 */
export function linkify(text: string, issues: string | null): Segment[] {
  const out: Segment[] = [];
  let at = 0;
  const plain = (s: string) => {
    if (!s) return;
    const last = out[out.length - 1];
    if (last && !last.url) last.text += s;
    else out.push({ text: s });
  };
  for (const m of text.matchAll(LINK)) {
    const start = m.index!;
    if (m[1]) {
      // Sentence punctuation after a URL isn't part of it.
      const url = m[1].replace(/[.,;:!?)\]]+$/, '');
      plain(text.slice(at, start));
      out.push({ text: url, url });
      at = start + url.length;
    } else if (issues) {
      const lead = m[2];
      plain(text.slice(at, start) + lead);
      out.push({ text: `#${m[3]}`, url: `${issues}/${m[3]}` });
      at = start + m[0].length;
    }
  }
  plain(text.slice(at));
  return out;
}
