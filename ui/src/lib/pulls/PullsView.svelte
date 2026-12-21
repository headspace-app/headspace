<script lang="ts">
  // The Pull Requests view: a bar (remote, Open / Closed / All, filter, New Pull Request),
  // the list on the left and the selected pull request on the right. Without a hosted remote
  // or a signed-in account it says what to do instead.
  import { ExternalLink, GitPullRequest, Plus, RefreshCw, Search } from '@lucide/svelte';
  import { accounts } from '../accounts/accounts.svelte';
  import { relativeTime } from '../format';
  import type { PullState } from '../ipc';
  import type { RepoTab } from '../repo/repo.svelte';
  import { panes, setPane } from '../ui/panes.svelte';
  import Placeholder from '../ui/Placeholder.svelte';
  import Splitter from '../ui/Splitter.svelte';
  import { createPullRequest, hostedRemotes, openWeb } from './actions';
  import { pullsUrl, siteName } from '../hosting';
  import PullDetail from './PullDetail.svelte';
  import PullIcon from './PullIcon.svelte';
  import { pullsOf } from './state.svelte';

  let { repo }: { repo: RepoTab } = $props();
  const pulls = $derived(pullsOf(repo));
  const remotes = $derived(hostedRemotes(repo));
  const remote = $derived(pulls.hosted);
  const account = $derived(remote ? accounts.forHost(remote.repo.host) : undefined);

  const states: { id: PullState; label: string }[] = [
    { id: 'open', label: 'Open' },
    { id: 'closed', label: 'Closed' },
    { id: 'all', label: 'All' },
  ];

  $effect(() => {
    if (!accounts.loaded) void accounts.refresh().catch(() => {});
  });

  // After signing in or out, the remotes' accounts change.
  $effect(() => {
    void accounts.version;
    void repo.loadHosted();
  });

  // Load when the view first shows for a remote with an account, and again after signing in.
  let loadedFor = '';
  $effect(() => {
    const key = remote && account ? `${remote.remote}:${account.id}:${pulls.state}:${accounts.version}` : '';
    if (key && key !== loadedFor) {
      loadedFor = key;
      void pulls.load().then(() => {
        if (pulls.selected === null && !repo.pullToShow && pulls.list.length) void pulls.select(pulls.list[0].number);
      });
    }
  });

  // A pull request just created (or asked for elsewhere): show it.
  $effect(() => {
    const want = repo.pullToShow;
    if (!want || !account) return;
    repo.pullToShow = null;
    pulls.remote = want.remote;
    void pulls.load().then(() => pulls.select(want.number));
  });

  function setState(s: PullState) {
    pulls.state = s;
    pulls.selected = null;
    pulls.view = null;
  }

  function setRemote(name: string) {
    pulls.remote = name;
    pulls.list = [];
    pulls.selected = null;
    pulls.view = null;
  }

  async function refresh() {
    await pulls.load();
    if (pulls.selected !== null) await pulls.select(pulls.selected);
  }

  function onKey(e: KeyboardEvent) {
    const list = pulls.shown;
    if (!list.length || (e.key !== 'ArrowDown' && e.key !== 'ArrowUp')) return;
    e.preventDefault();
    const i = list.findIndex((p) => p.number === pulls.selected);
    const next = e.key === 'ArrowDown' ? Math.min(list.length - 1, i + 1) : Math.max(0, i - 1);
    void pulls.select(list[next].number);
    document.getElementById(`pull-${repo.id}-${list[next].number}`)?.scrollIntoView({ block: 'nearest' });
  }
</script>

{#if !remotes.length}
  <Placeholder icon={GitPullRequest} title="No hosted remote" text="Pull requests show here for repositories with a remote on GitHub, GitLab or Bitbucket. Add one with “Add Remote…” in the sidebar. For GitHub Enterprise or your own GitLab server, sign in to it first." />
{:else if !remote}
  <Placeholder icon={GitPullRequest} title="Pull Requests" text="Reading remotes…" />
{:else if accounts.loaded && !account}
  <Placeholder icon={GitPullRequest} title="Sign in to see pull requests" text="Sign in to {remote.repo.host} to see the pull requests of {remote.repo.owner}/{remote.repo.name}, check them out and create new ones.">
    <button class="btn primary" onclick={() => (accounts.signIn = { service: remote.service ?? undefined, host: remote.repo.host })}>Sign In to {siteName(remote)}…</button>
  </Placeholder>
{:else}
  <div class="pulls">
    <div class="bar">
      {#if remotes.length > 1}
        <select value={remote.remote} onchange={(e) => setRemote(e.currentTarget.value)} title="Remote">
          {#each remotes as r (r.remote)}<option value={r.remote}>{r.remote} · {r.repo.owner}/{r.repo.name}</option>{/each}
        </select>
      {:else}
        <span class="repo-name">{remote.repo.owner}/{remote.repo.name}</span>
      {/if}
      <div class="segmented" role="tablist">
        {#each states as s (s.id)}
          <button role="tab" aria-selected={pulls.state === s.id} class:on={pulls.state === s.id} onclick={() => setState(s.id)}>{s.label}</button>
        {/each}
      </div>
      <label class="filter">
        <Search size={13} />
        <input type="search" placeholder="Filter by title, #, author, branch" bind:value={pulls.filter} spellcheck="false" />
      </label>
      <span class="spacer"></span>
      <button class="icon" title="Refresh" aria-label="Refresh" disabled={pulls.loading} onclick={refresh}><RefreshCw size={14} /></button>
      <button class="icon" title="Open on {siteName(remote)}" aria-label="Open on {siteName(remote)}" onclick={() => openWeb(pullsUrl(remote), repo)}><ExternalLink size={14} /></button>
      <button class="btn small new" disabled={repo.busy} onclick={() => void createPullRequest(repo)}><Plus size={13} /> New Pull Request</button>
    </div>

    <div class="split">
      <div class="list" style:width="{panes.pullList}px" role="listbox" tabindex="0" aria-label="Pull requests" onkeydown={onKey}>
        {#if pulls.error}
          <div class="message error">
            <p>{pulls.error}</p>
            <button class="btn small" onclick={() => void pulls.load()}>Try Again</button>
          </div>
        {/if}
        {#each pulls.shown as p (p.number)}
          <button
            id="pull-{repo.id}-{p.number}"
            class="row"
            class:on={pulls.selected === p.number}
            role="option"
            aria-selected={pulls.selected === p.number}
            tabindex="-1"
            onclick={() => void pulls.select(p.number)}
          >
            <PullIcon pull={p} />
            <span class="text">
              <span class="title">{p.title}</span>
              <span class="sub">#{p.number} · {p.author} · {relativeTime(p.updated)}{#each p.labels.slice(0, 3) as l (l)}<span class="label">{l}</span>{/each}</span>
            </span>
          </button>
        {:else}
          {#if !pulls.loading && !pulls.error}
            <p class="message">{pulls.filter ? 'No pull requests match.' : pulls.state === 'open' ? 'No open pull requests.' : 'No pull requests.'}</p>
          {/if}
        {/each}
        {#if pulls.loading}<p class="message">Loading…</p>{/if}
        {#if pulls.more && !pulls.loading}
          <button class="btn small more" onclick={() => void pulls.load(true)}>Load More</button>
        {/if}
      </div>
      <Splitter axis="x" size={panes.pullList} min={240} max={640} onchange={(s) => setPane('pullList', s)} />
      <div class="pane">
        {#if pulls.view}
          <PullDetail {repo} {remote} {pulls} view={pulls.view} />
        {:else if pulls.viewError}
          <div class="message error"><p>{pulls.viewError}</p><button class="btn small" onclick={() => void pulls.select(pulls.selected)}>Try Again</button></div>
        {:else if pulls.viewLoading}
          <p class="message">Loading…</p>
        {:else}
          <Placeholder icon={GitPullRequest} title="No pull request selected" text="Select a pull request to see its description, checks, commits and files." />
        {/if}
      </div>
    </div>
  </div>
{/if}

<style>
  .pulls {
    height: 100%;
    display: flex;
    flex-direction: column;
  }
  .bar {
    flex: none;
    display: flex;
    align-items: center;
    gap: 10px;
    height: 40px;
    padding: 0 12px;
    border-bottom: 1px solid var(--border);
  }
  .repo-name {
    font-weight: 600;
  }
  .segmented {
    display: flex;
    padding: 2px;
    background: var(--bg-chip);
    border: 1px solid var(--border);
    border-radius: 7px;
  }
  .segmented button {
    height: 22px;
    padding: 0 10px;
    font: inherit;
    font-size: 12px;
    color: var(--fg-muted);
    background: none;
    border: none;
    border-radius: 5px;
  }
  .segmented button.on {
    color: var(--fg);
    background: var(--bg-active);
  }
  .filter {
    display: flex;
    align-items: center;
    gap: 6px;
    width: 260px;
    padding: 0 8px;
    color: var(--fg-muted);
    background: var(--bg-chip);
    border: 1px solid var(--border);
    border-radius: 6px;
  }
  .filter input {
    flex: 1;
    min-width: 0;
    height: 24px;
    font: inherit;
    font-size: 12.5px;
    color: var(--fg);
    background: none;
    border: none;
    outline: none;
  }
  .spacer {
    flex: 1;
  }
  .icon {
    display: flex;
    padding: 4px;
    color: var(--fg-muted);
    background: none;
    border: none;
    border-radius: 4px;
  }
  .icon:hover:not(:disabled) {
    color: var(--fg);
    background: var(--bg-hover);
  }
  .new {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }
  .split {
    flex: 1;
    min-height: 0;
    display: flex;
  }
  .list {
    flex: none;
    min-width: 0;
    overflow: auto;
    outline: none;
    border-right: 1px solid var(--border);
  }
  .row {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    width: 100%;
    padding: 7px 12px;
    font: inherit;
    color: var(--fg);
    text-align: left;
    background: none;
    border: none;
    border-bottom: 1px solid var(--border);
  }
  .row :global(.icon) {
    margin-top: 1px;
  }
  .row:hover {
    background: var(--bg-hover);
  }
  .row.on {
    background: var(--selection);
  }
  .list:focus-within .row.on {
    color: var(--selection-fg);
  }
  .text {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .title {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-weight: 500;
  }
  .sub {
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: 11.5px;
    color: var(--fg-muted);
    white-space: nowrap;
    overflow: hidden;
  }
  .row.on .sub {
    color: inherit;
    opacity: 0.8;
  }
  .label {
    padding: 0 6px;
    font-size: 10.5px;
    background: var(--bg-chip);
    border: 1px solid var(--border);
    border-radius: 8px;
  }
  .message {
    margin: 0;
    padding: 14px 12px;
    color: var(--fg-muted);
  }
  .message p {
    margin: 0 0 8px;
  }
  .error {
    color: var(--danger);
    white-space: pre-wrap;
  }
  .more {
    margin: 10px 12px;
  }
  .pane {
    flex: 1;
    min-width: 0;
  }
</style>
