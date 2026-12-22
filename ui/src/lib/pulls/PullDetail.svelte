<script lang="ts">
  // One pull request: title, state, branches and actions over three tabs: Overview (the
  // description, checks and reviews, and the conversation), Commits, and Files (each file's
  // changes as the hosting service sends them, with review comments under their lines).
  import { CircleCheck, CircleDashed, CircleMinus, CircleX, ExternalLink, GitBranch, MessageSquare } from '@lucide/svelte';
  import { writeText } from '../clipboard';
  import DiffView from '../diff/DiffView.svelte';
  import { markdownRender, repoFindCommit, type CheckState, type FileStatus, type HostedRemote, type PullFile, type PullView } from '../ipc';
  import { relativeTime, shortSha } from '../format';
  import type { RepoTab } from '../repo/repo.svelte';
  import { panes, setPane } from '../ui/panes.svelte';
  import { popup } from '../ui/menu';
  import Splitter from '../ui/Splitter.svelte';
  import StatusBadge from '../ui/StatusBadge.svelte';
  import { checkoutPullRequest, mergePullRequest, openWeb, reviewPullRequest, setPullRequestOpen } from './actions';
  import * as ipc from '../ipc';
  import type { ReviewComment } from '../ipc';
  import CommentBody from './CommentBody.svelte';
  import Thread from './Thread.svelte';
  import Linked from './Linked.svelte';
  import Markdown from '../ui/Markdown.svelte';
  import PullIcon from './PullIcon.svelte';
  import { checksSummary, groupThreads, reviewSummary } from './pulls';
  import { commitUrl, filesBase, issuesBase, serviceName, siteName } from '../hosting';
  import type { PullsState } from './state.svelte';

  let { repo, remote, pulls, view }: { repo: RepoTab; remote: HostedRemote; pulls: PullsState; view: PullView } = $props();

  const d = $derived(view.detail);
  const checks = $derived(checksSummary(view.checks));
  const reviews = $derived(reviewSummary(view.reviews));
  const sameRepo = $derived(d.headRepo?.toLowerCase() === `${remote.repo.owner}/${remote.repo.name}`.toLowerCase());
  const file = $derived(view.files.find((f) => f.path === pulls.file) ?? null);
  const site = $derived(siteName(remote));
  const files = $derived(filesBase(remote.webUrl, d.headSha, remote.service));
  const issues = $derived(issuesBase(remote.webUrl, remote.service));
  /** The description as Markdown (plain text until it is rendered, or if that fails). */
  let bodyHtml = $state<string | null>(null);
  $effect(() => {
    const text = d.body.trim();
    let stale = false;
    bodyHtml = null;
    if (text)
      markdownRender(text, files)
        .then((h) => !stale && (bodyHtml = h))
        .catch(() => {});
    return () => (stale = true);
  });

  // ---- Conversation and review comments

  let comment = $state('');
  let sending = $state(false);

  async function sendComment() {
    const body = comment.trim();
    if (!body || sending) return;
    sending = true;
    try {
      const c = await ipc.repoPullRequestComment(repo.id, remote.remote, d.number, body);
      view.comments.push(c);
      comment = '';
    } catch (e) {
      repo.notice = `Could not comment: ${e}`;
    } finally {
      sending = false;
    }
  }

  /** Review comment threads, each oldest first (in the order their first comment came). */
  const threads = $derived(groupThreads(view.reviewComments));
  const fileThreads = $derived(threads.filter((t) => t[0].path === pulls.file));
  const threadCount = (path: string) => threads.filter((t) => t[0].path === path).length;

  type Spot = { path: string; oldPath: string | null; side: 'RIGHT' | 'LEFT'; line: number; otherLine: number | null };
  /** A new comment being written on a line of the file shown. */
  let drafting = $state<Spot | null>(null);

  async function sendLine(body: string, at: Spot | null, thread: string | null): Promise<boolean> {
    try {
      const spot = at ?? { path: '', oldPath: null, side: 'RIGHT' as const, line: 0, otherLine: null };
      const c = await ipc.repoPullRequestLineComment(repo.id, remote.remote, d.number, d.headSha, { body, ...spot }, thread);
      view.reviewComments.push(c);
      if (!thread) drafting = null;
      return true;
    } catch (e) {
      repo.notice = `Could not comment: ${e}`;
      return false;
    }
  }

  const here = (t: ReviewComment[], old: number | null, now: number | null) =>
    t[0].line !== null && (t[0].side === 'LEFT' ? t[0].line === old : t[0].line === now);

  /** The commit is in this repository (fetched): it can be shown in the commit list. */
  let local = $state<Set<string>>(new Set());

  const statusOf = (f: PullFile): FileStatus =>
    f.status === 'removed' ? 'deleted'
    : f.status === 'added' || f.status === 'renamed' || f.status === 'copied' ? f.status
    : 'modified';

  const checkLook: Record<CheckState, { icon: typeof CircleCheck; color: string; label: string }> = {
    success: { icon: CircleCheck, color: 'var(--success)', label: 'Passed' },
    failure: { icon: CircleX, color: 'var(--danger)', label: 'Failed' },
    pending: { icon: CircleDashed, color: 'var(--warning)', label: 'Pending' },
    neutral: { icon: CircleMinus, color: 'var(--fg-muted)', label: 'Neutral' },
    skipped: { icon: CircleMinus, color: 'var(--fg-faint)', label: 'Skipped' },
  };

  $effect(() => {
    // Which of the pull request's commits are already here, for "Show in Commits".
    const shas = view.commits.map((c) => c.sha);
    let stale = false;
    void Promise.all(shas.map((s) => repoFindCommit(repo.id, s).then((i) => (i === null ? null : s), () => null))).then(
      (found) => !stale && (local = new Set(found.filter((s): s is string => !!s))),
    );
    return () => (stale = true);
  });

  async function showCommit(sha: string) {
    repo.view = 'commits';
    if (!(await repo.selectOid(sha))) await repo.showCommit(sha);
  }

  function commitMenu(e: MouseEvent, sha: string) {
    e.preventDefault();
    void popup(
      [
        { label: 'Show in Commits', enabled: local.has(sha), action: () => void showCommit(sha) },
        { label: `Open on ${site}`, action: () => openWeb(commitUrl(remote.webUrl, sha, remote.service), repo) },
        'separator',
        { label: 'Copy SHA', action: () => void writeText(sha) },
      ],
      { x: e.clientX, y: e.clientY },
    );
  }
</script>

<div class="detail">
  <header>
    <div class="title-row">
      <PullIcon pull={d} size={18} />
      <h2><span class="selectable">{d.title}</span> <span class="number">#{d.number}</span></h2>
    </div>
    <div class="meta">
      <span class="state {d.state}">{d.state === 'open' && d.draft ? 'Draft' : d.state[0].toUpperCase() + d.state.slice(1)}</span>
      <span><b>{d.author}</b> wants to merge {d.commits} {d.commits === 1 ? 'commit' : 'commits'} into</span>
      <span class="branch mono">{d.baseRef}</span>
      <span>from</span>
      <span class="branch mono" title={d.headRepo ?? 'deleted repository'}>{sameRepo ? d.headRef : `${d.headRepo?.split('/')[0] ?? '?'}:${d.headRef}`}</span>
    </div>
    <div class="actions">
      <button class="btn small" disabled={repo.busy || d.state === 'merged' || (!sameRepo && !d.headRepo && d.state !== 'open')} onclick={() => void checkoutPullRequest(repo, remote, d)}><GitBranch size={13} /> Check Out</button>
      <button class="btn small" onclick={() => openWeb(d.url, repo)}><ExternalLink size={13} /> Open on {site}</button>
      {#if d.state === 'open'}
        <button class="btn small" disabled={d.draft} title={d.draft ? `A draft can be merged once it is marked ready (on ${site})` : ''} onclick={() => void mergePullRequest(repo, remote, pulls, view)}>Merge…</button>
        <button class="btn small" onclick={() => void reviewPullRequest(repo, remote, pulls, d.number)}>Review…</button>
        <button class="btn small" onclick={() => void setPullRequestOpen(repo, remote, pulls, d.number, false)}>Close</button>
      {:else if d.state === 'closed' && remote.service !== 'bitbucket'}
        <button class="btn small" onclick={() => void setPullRequestOpen(repo, remote, pulls, d.number, true)}>Reopen</button>
      {/if}
      <span class="stats"><span class="add">+{d.additions}</span> <span class="del">−{d.deletions}</span> in {d.changedFiles} {d.changedFiles === 1 ? 'file' : 'files'}</span>
    </div>
    <div class="tabs" role="tablist">
      <button role="tab" aria-selected={pulls.tab === 'overview'} class:on={pulls.tab === 'overview'} onclick={() => (pulls.tab = 'overview')}>Overview</button>
      <button role="tab" aria-selected={pulls.tab === 'commits'} class:on={pulls.tab === 'commits'} onclick={() => (pulls.tab = 'commits')}>Commits <span class="count">{view.commits.length}</span></button>
      <button role="tab" aria-selected={pulls.tab === 'files'} class:on={pulls.tab === 'files'} onclick={() => (pulls.tab = 'files')}>Files <span class="count">{view.files.length}</span></button>
    </div>
  </header>

  {#if pulls.tab === 'overview'}
    <div class="overview">
      {#each view.problems ?? [] as p (p)}<p class="muted">{p}</p>{/each}
      <section>
        <h3>Description</h3>
        {#if d.body.trim()}
          {#if bodyHtml !== null}<Markdown html={bodyHtml} />{:else}<div class="body selectable"><Linked text={d.body.trim()} {issues} /></div>{/if}
        {:else}
          <p class="muted">No description.</p>
        {/if}
        {#if d.labels.length}
          <div class="labels">{#each d.labels as l (l)}<span class="label">{l}</span>{/each}</div>
        {/if}
      </section>

      <section>
        <h3>Checks <span class="summary {checks.state}">{checks.text}</span></h3>
        {#if view.checksError}
          <p class="muted">Checks could not be read: {view.checksError}</p>
        {/if}
        {#each view.checks as c (c.name + c.url)}
          {@const look = checkLook[c.state]}
          {@const Icon = look.icon}
          <div class="check">
            <span style:color={look.color} title={look.label}><Icon size={15} /></span>
            <span class="check-name">{c.name}</span>
            {#if c.detail}<span class="muted ellipsis">{c.detail}</span>{/if}
            {#if c.url}<button class="link" onclick={() => openWeb(c.url!, repo)}>Details</button>{/if}
          </div>
        {/each}
      </section>

      <section>
        <h3>Reviews</h3>
        {#if !view.reviews.length && !d.reviewers.length}<p class="muted">No reviews yet.</p>{/if}
        {#each view.reviews as r (r.author)}
          <div class="review">
            {#if r.state === 'APPROVED'}<span style:color="var(--success)"><CircleCheck size={15} /></span>
            {:else if r.state === 'CHANGES_REQUESTED'}<span style:color="var(--danger)"><CircleX size={15} /></span>
            {:else}<span style:color="var(--fg-muted)"><CircleMinus size={15} /></span>{/if}
            <b>{r.author}</b>
            <span class="muted">{r.state === 'APPROVED' ? 'approved' : r.state === 'CHANGES_REQUESTED' ? 'requested changes' : r.state === 'DISMISSED' ? 'review dismissed' : 'commented'}{r.time ? ` ${relativeTime(r.time)}` : ''}</span>
          </div>
        {/each}
        {#each d.reviewers.filter((x) => !view.reviews.some((r) => r.author === x)) as x (x)}
          <div class="review"><span style:color="var(--warning)"><CircleDashed size={15} /></span><b>{x}</b><span class="muted">review requested</span></div>
        {/each}
        {#if reviews.changes.length === 0 && reviews.approved.length && d.state === 'open'}
          <p class="muted small">Approved by {reviews.approved.join(', ')}.</p>
        {/if}
      </section>
      <section>
        <h3>Conversation <span class="count">{view.comments.length || ''}</span></h3>
        {#each view.comments as c (c.id)}
          <div class="conv">
            <div class="conv-who"><b>{c.author}</b> <button class="link" onclick={() => openWeb(c.url, repo)}>{relativeTime(c.time)}</button></div>
            <CommentBody text={c.body} {files} {issues} />
          </div>
        {:else}
          <p class="muted">No comments yet.</p>
        {/each}
        <textarea
          class="new-comment"
          rows="3"
          placeholder="Leave a comment (Markdown)"
          bind:value={comment}
          onkeydown={(e) => {
            if (e.key === 'Enter' && (e.metaKey || e.ctrlKey)) {
              e.preventDefault();
              void sendComment();
            }
          }}
        ></textarea>
        <div class="comment-actions"><button class="btn small primary" disabled={!comment.trim() || sending} onclick={sendComment}>{sending ? 'Sending…' : 'Comment'}</button></div>
      </section>
      {#if d.state === 'open' && d.mergeable === false}
        <p class="conflict">This pull request has conflicts with {d.baseRef} that must be resolved.</p>
      {/if}
    </div>
  {:else if pulls.tab === 'commits'}
    <div class="commits">
      {#each view.commits as c (c.sha)}
        <button class="commit" ondblclick={() => local.has(c.sha) && void showCommit(c.sha)} oncontextmenu={(e) => commitMenu(e, c.sha)} title={local.has(c.sha) ? 'Double-click to show in Commits' : 'Not fetched yet: check out the pull request to get its commits'}>
          <span class="subject"><Linked text={c.summary} {issues} /></span>
          <span class="muted">{c.author}</span>
          <span class="muted">{c.time ? relativeTime(c.time) : ''}</span>
          <span class="sha mono" class:missing={!local.has(c.sha)}>{shortSha(c.sha)}</span>
        </button>
      {:else}
        <p class="muted pad">No commits.</p>
      {/each}
      {#if d.commits > view.commits.length}<p class="muted pad">{serviceName(remote.service)} lists the first {view.commits.length} of {d.commits} commits.</p>{/if}
    </div>
  {:else}
    <div class="files">
      <div class="file-list" style:width="{panes.fileList}px">
        {#each view.files as f (f.path)}
          <button class="file" class:on={pulls.file === f.path} onclick={() => (pulls.file = f.path)} title={f.previousPath ? `${f.previousPath} → ${f.path}` : f.path}>
            <StatusBadge status={statusOf(f)} />
            <span class="path ellipsis">{f.path}</span>
            {#if threadCount(f.path)}<span class="threads" title="Review comment threads"><MessageSquare size={11} /> {threadCount(f.path)}</span>{/if}
            <span class="add">+{f.additions}</span><span class="del">−{f.deletions}</span>
          </button>
        {/each}
        {#if d.changedFiles > view.files.length}<p class="muted pad">{serviceName(remote.service)} lists the first {view.files.length} of {d.changedFiles} files.</p>{/if}
      </div>
      <Splitter axis="x" size={panes.fileList} min={180} max={600} onchange={(s) => setPane('fileList', s)} />
      <div class="diff">
        {#if file}
          {#key file.path}
            {@const outdated = fileThreads.filter((t) => t[0].line === null)}
            {#if outdated.length}
              <details class="outdated">
                <summary>{outdated.length} outdated {outdated.length === 1 ? 'thread' : 'threads'} (the code changed since)</summary>
                {#each outdated as t (t[0].id)}
                  <Thread comments={t} {files} {issues} {site} onsend={(b) => sendLine(b, null, t[0].thread)} onopen={(u) => openWeb(u, repo)} />
                {/each}
              </details>
            {/if}
            {#snippet notes(old: number | null, now: number | null)}
              {#each fileThreads.filter((t) => here(t, old, now)) as t (t[0].id)}
                <Thread comments={t} {files} {issues} {site} onsend={(b) => sendLine(b, null, t[0].thread)} onopen={(u) => openWeb(u, repo)} />
              {/each}
              {#if drafting && drafting.path === file?.path && (drafting.side === 'LEFT' ? drafting.line === old : drafting.line === now)}
                {@const at = drafting}
                <Thread comments={[]} fresh {files} {issues} {site} onsend={(b) => sendLine(b, at, null)} oncancel={() => (drafting = null)} />
              {/if}
            {/snippet}
            <DiffView
              target={{ kind: 'patch', key: `${repo.id}:${d.number}:${d.headSha}`, patch: file.patch }}
              file={{ path: file.path, oldPath: file.previousPath, status: statusOf(file) }}
              annotate={notes}
              oncomment={d.state === 'open' ? (side, line, otherLine) => (drafting = { path: file.path, oldPath: file.previousPath, side, line, otherLine }) : undefined}
            />
          {/key}
        {:else}
          <p class="muted pad">Select a file.</p>
        {/if}
      </div>
    </div>
  {/if}
</div>

<style>
  .detail {
    height: 100%;
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  header {
    flex: none;
    padding: 12px 16px 0;
    border-bottom: 1px solid var(--border);
  }
  .title-row {
    display: flex;
    align-items: flex-start;
    gap: 8px;
  }
  .title-row :global(.icon) {
    margin-top: 2px;
  }
  h2 {
    margin: 0;
    font-size: 15px;
    line-height: 1.35;
  }
  .number {
    font-weight: 400;
    color: var(--fg-muted);
  }
  .meta {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    margin: 8px 0;
    font-size: 12.5px;
    color: var(--fg-muted);
  }
  .meta b {
    color: var(--fg);
  }
  .state {
    padding: 1px 8px;
    font-weight: 600;
    color: #fff;
    border-radius: 10px;
  }
  .state.open {
    background: var(--success);
  }
  .state.merged {
    background: var(--merged);
  }
  .state.closed {
    background: var(--danger);
  }
  .branch {
    padding: 0 6px;
    font-size: 11.5px;
    color: var(--fg);
    background: var(--bg-chip);
    border: 1px solid var(--border);
    border-radius: 4px;
  }
  .mono {
    font-family: var(--font-mono);
  }
  .actions {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 8px;
  }
  .actions .btn {
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }
  .stats {
    margin-left: auto;
    font-size: 12px;
    color: var(--fg-muted);
  }
  .add {
    color: var(--status-added);
    font-family: var(--font-mono);
    font-size: 11.5px;
  }
  .del {
    color: var(--status-deleted);
    font-family: var(--font-mono);
    font-size: 11.5px;
  }
  .tabs {
    display: flex;
    gap: 2px;
  }
  .tabs button {
    padding: 6px 12px;
    font: inherit;
    font-size: 12.5px;
    color: var(--fg-muted);
    background: none;
    border: none;
    border-bottom: 2px solid transparent;
  }
  .tabs button.on {
    color: var(--fg);
    border-bottom-color: var(--accent);
  }
  .count {
    margin-left: 3px;
    padding: 0 6px;
    font-size: 11px;
    background: var(--bg-chip);
    border-radius: 8px;
  }
  .overview {
    flex: 1;
    min-height: 0;
    overflow: auto;
    padding: 4px 16px 16px;
  }
  section {
    padding: 10px 0;
    border-bottom: 1px solid var(--border);
  }
  section:last-of-type {
    border-bottom: none;
  }
  h3 {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 0 0 8px;
    font-size: 12.5px;
  }
  .summary {
    font-weight: 400;
    color: var(--fg-muted);
  }
  .summary.failure {
    color: var(--danger);
  }
  .summary.success {
    color: var(--success);
  }
  .summary.pending {
    color: var(--warning);
  }
  .body {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    line-height: 1.5;
  }
  .labels {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    margin-top: 8px;
  }
  .label {
    padding: 0 8px;
    font-size: 11.5px;
    background: var(--bg-chip);
    border: 1px solid var(--border);
    border-radius: 10px;
  }
  .check,
  .review {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 26px;
  }
  .check span,
  .review span {
    display: inline-flex;
  }
  .check-name {
    flex: none;
    font-weight: 500;
  }
  .ellipsis {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .muted {
    color: var(--fg-muted);
  }
  .small {
    font-size: 12px;
  }
  .pad {
    padding: 12px 16px;
  }
  .link {
    margin-left: auto;
    padding: 0;
    font: inherit;
    font-size: 12px;
    color: var(--accent);
    background: none;
    border: none;
  }
  .conflict {
    padding: 8px 10px;
    color: var(--warning);
    background: color-mix(in srgb, var(--warning) 10%, transparent);
    border-radius: 6px;
  }
  .commits {
    flex: 1;
    min-height: 0;
    overflow: auto;
  }
  .commit {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto auto auto;
    gap: 12px;
    align-items: center;
    width: 100%;
    height: var(--row-height);
    padding: 0 16px;
    font: inherit;
    color: var(--fg);
    text-align: left;
    background: none;
    border: none;
  }
  .commit:hover {
    background: var(--bg-hover);
  }
  .subject {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .sha {
    font-size: 11.5px;
    color: var(--fg-muted);
  }
  .sha.missing {
    color: var(--fg-faint);
  }
  .files {
    flex: 1;
    min-height: 0;
    display: flex;
  }
  .file-list {
    flex: none;
    min-width: 0;
    overflow: auto;
    border-right: 1px solid var(--border);
  }
  .file {
    display: flex;
    align-items: center;
    gap: 6px;
    width: 100%;
    height: var(--row-height);
    /* Up to 3,000 files: rows out of view aren't laid out or drawn. */
    content-visibility: auto;
    contain-intrinsic-size: auto var(--row-height);
    padding: 0 10px;
    font: inherit;
    color: var(--fg);
    text-align: left;
    background: none;
    border: none;
  }
  .file:hover {
    background: var(--bg-hover);
  }
  .file.on {
    color: var(--selection-fg);
    background: var(--selection);
  }
  .path {
    flex: 1;
  }
  .diff {
    flex: 1;
    min-width: 0;
  }
  .conv {
    padding: 8px 0;
    border-bottom: 1px solid var(--border);
  }
  .conv-who {
    display: flex;
    gap: 8px;
    align-items: baseline;
    margin-bottom: 2px;
  }
  .new-comment {
    display: block;
    width: 100%;
    margin-top: 10px;
    box-sizing: border-box;
    font: inherit;
    resize: vertical;
  }
  .comment-actions {
    display: flex;
    justify-content: flex-end;
    margin-top: 6px;
  }
  .threads {
    flex: none;
    display: inline-flex;
    align-items: center;
    gap: 2px;
    font-size: 11.5px;
    color: var(--fg-muted);
  }
  .outdated {
    padding: 6px 12px;
    border-bottom: 1px solid var(--border);
    font-size: 12.5px;
    color: var(--fg-muted);
  }
  .outdated summary {
    cursor: pointer;
  }
</style>
