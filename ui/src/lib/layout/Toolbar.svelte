<script lang="ts">
  import { withShortcut } from '../accelerator';
  import { updates } from '../updates.svelte';
  import { acceleratorOf } from '../commands';
  // Main toolbar, one row: branch switcher, git actions, progress, search, settings.
  // Everything repository-related is disabled on a Repository Manager tab and while a git
  // operation runs.
  import {
    Archive,
    ArrowDown,
    ArrowDownUp,
    ArrowUp,
    ChevronsUpDown,
    CircleArrowDown,
    Command,
    Database,
    GitBranch,
    LoaderCircle,
    Plus,
    RefreshCw,
    Search,
    Settings,
    SquareTerminal,
    X,
  } from '@lucide/svelte';
  import type { Component } from 'svelte';
  import type { RepoTab } from '../repo/repo.svelte';
  import * as actions from '../repo/actions';
  import { popup, type MenuEntry } from '../ui/menu';

  interface Props {
    repo: RepoTab | null;
    onQuickLaunch: () => void;
    onSettings: () => void;
    onStash: () => void;
  }
  let { repo, onQuickLaunch, onSettings, onStash }: Props = $props();

  let searchInput = $state<HTMLInputElement>();

  // ⌘F / Ctrl+F (Find Commits) focuses the search.
  $effect(() => {
    if (repo?.searchFocus) {
      searchInput?.focus();
      searchInput?.select();
    }
  });

  function searchKey(e: KeyboardEvent) {
    if (!repo) return;
    if (e.key === 'Enter') {
      e.preventDefault();
      if (repo.view !== 'commits') repo.view = 'commits';
      void repo.gotoMatch(e.shiftKey);
    } else if (e.key === 'Escape') {
      e.preventDefault();
      repo.clearFilter();
    }
  }

  const branch = $derived.by(() => {
    if (!repo) return null;
    const h = repo.info.head;
    if (h.unborn) return `${h.branch ?? 'main'} (no commits)`;
    if (h.detached) return `detached ${h.oid?.slice(0, 7) ?? ''}`;
    return h.branch ?? '';
  });
  const counts = $derived.by(() => {
    if (!repo) return '';
    const h = repo.info.head;
    return [h.ahead ? `${h.ahead}↑` : '', h.behind ? `${h.behind}↓` : ''].filter(Boolean).join(' ');
  });
  const inProgress = $derived(repo && repo.info.state !== 'clean' ? `${repo.info.state} in progress` : null);

  /** Local branches; picking one switches to it (offering to stash local changes in the way). */
  function switcher() {
    if (!repo) return;
    const r = repo;
    const branches = r.refs?.branches ?? [];
    const entries: MenuEntry[] = branches.length
      ? branches.map((b) => ({
          label: `${b.isHead ? '✓ ' : '    '}${b.name}`,
          enabled: !b.isHead && !r.busy,
          action: () => void actions.checkout(r, b.name),
        }))
      : [{ label: 'No branches yet', action: () => {}, enabled: false }];
    entries.push('separator', { label: 'New Branch…', enabled: !r.busy && !r.info.head.unborn, action: () => void actions.newBranch(r) });
    void popup(entries);
  }

  const idle = $derived(!!repo && !repo.busy);
  const run = (f: (r: RepoTab) => unknown) => () => repo && void f(repo);
</script>

{#snippet action(icon: Component, label: string, opts: { onclick: () => void; title: string })}
  {@const Icon = icon}
  <button class="action" disabled={!idle} title={opts.title} onclick={opts.onclick}>
    <span>{label}</span><Icon size={14} strokeWidth={1.8} />
  </button>
{/snippet}

<header class="toolbar" data-tauri-drag-region>
  <button
    class="switcher"
    onclick={switcher}
    disabled={!repo}
    title={repo ? `Switch branch${inProgress ? ` — ${inProgress}` : ''}` : 'Open a repository to switch branches'}
  >
    <Database size={14} strokeWidth={1.8} />
    {#if repo}
      <span class="repo-name">{repo.info.name}</span>
      <span class="sep">/</span>
      <span class="branch-name"><GitBranch size={12} strokeWidth={2} />{branch}</span>
      {#if counts}<span class="counts">{counts}</span>{/if}
      {#if inProgress}<span class="state">{inProgress}</span>{/if}
    {:else}
      <span class="repo-name muted">No repository</span>
    {/if}
    <ChevronsUpDown size={13} class="chev" />
  </button>

  <div class="actions" data-tauri-drag-region>
    {@render action(RefreshCw, 'Fetch', { onclick: run(actions.fetchDialog), title: 'Fetch from remotes' })}
    {@render action(ArrowDown, 'Pull', { onclick: run(actions.pullDialog), title: 'Pull into the current branch' })}
    {@render action(ArrowUp, 'Push', { onclick: run((r) => actions.pushDialog(r)), title: 'Push the current branch' })}
    {@render action(Plus, 'Branch', { onclick: run((r) => actions.newBranch(r)), title: 'New branch' })}
    {@render action(Archive, 'Stash', { onclick: onStash, title: 'Stash local changes' })}
    {@render action(ArrowDownUp, 'Sync', { onclick: run(actions.sync), title: 'Pull from the upstream, then push' })}
    {@render action(SquareTerminal, 'Terminal', { onclick: run(actions.openTerminal), title: 'Open in the terminal app from Preferences' })}
  </div>

  <div class="spacer" data-tauri-drag-region>
    {#if repo?.busy}
      <span class="progress" title={repo.progress ?? 'Working…'}>
        <LoaderCircle size={15} class="spin" />
        {#if repo.progress}<span class="progress-text">{repo.progress}</span>{/if}
        {#if repo.cancellable}<button class="cancel" onclick={() => repo?.cancel()}>Cancel</button>{/if}
      </span>
    {/if}
  </div>

  <label class="search" class:disabled={!repo}>
    <Search size={14} strokeWidth={1.8} />
    {#if repo}
      <input
        bind:this={searchInput}
        type="search"
        placeholder="Search commits, branches, tags…"
        title={withShortcut('Search commits by subject, author or SHA (Enter: next match)', acceleratorOf('find'))}
        spellcheck="false"
        bind:value={repo.filter}
        oninput={() => repo?.searchCommits()}
        onkeydown={searchKey}
      />
      {#if repo.matches}<span class="count" title="Matching commits">{repo.matches.length.toLocaleString()}</span>{/if}
      {#if repo.filter}<button class="clear" title="Clear" onclick={() => repo?.clearFilter()}><X size={12} /></button>{/if}
    {:else}
      <input type="search" placeholder="Search commits, branches, tags…" disabled />
    {/if}
  </label>

  {#if updates.status === 'available' || updates.status === 'ready'}
    <button class="update" onclick={() => (updates.dialogOpen = true)} title="Headspace {updates.version} is available">
      <CircleArrowDown size={14} strokeWidth={1.8} />
      <span>{updates.status === 'ready' ? 'Restart to Update' : 'Update'}</span>
    </button>
  {/if}
  <button class="icon" onclick={onQuickLaunch} title={withShortcut('Quick Launch', acceleratorOf('quick-launch'))}><Command size={16} strokeWidth={1.7} /></button>
  <button class="icon" onclick={onSettings} title={withShortcut('Preferences', acceleratorOf('settings'))}><Settings size={16} strokeWidth={1.7} /></button>
</header>

<style>
  .toolbar {
    flex: none;
    display: flex;
    align-items: center;
    gap: 10px;
    height: 48px;
    padding: 0 12px;
    background: var(--bg-toolbar);
    border-bottom: 1px solid var(--border);
    box-sizing: border-box;
  }
  .switcher {
    flex: 0 1 auto;
    min-width: 0;
    max-width: 380px;
    display: flex;
    align-items: center;
    gap: 7px;
    height: 30px;
    padding: 0 10px;
    font: inherit;
    color: var(--fg);
    background: var(--bg-chip);
    border: 1px solid var(--border);
    border-radius: 7px;
    white-space: nowrap;
  }
  .switcher:hover:not(:disabled) {
    border-color: var(--border-strong);
  }
  .switcher:disabled {
    opacity: 0.6;
  }
  .switcher :global(svg) {
    flex: none;
    color: var(--fg-muted);
  }
  .repo-name {
    font-weight: 500;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .sep {
    color: var(--fg-faint);
  }
  .branch-name {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    min-width: 0;
    color: var(--fg-muted);
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .counts,
  .state {
    font-size: 11px;
    padding: 1px 5px;
    border-radius: 4px;
    font-variant-numeric: tabular-nums;
  }
  .counts {
    color: var(--accent);
    background: color-mix(in srgb, var(--accent) 14%, transparent);
  }
  .state {
    color: var(--status-conflict);
    background: color-mix(in srgb, var(--status-conflict) 16%, transparent);
  }
  .muted {
    color: var(--fg-muted);
  }
  .actions {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    overflow: hidden;
  }
  .action {
    flex: none;
    display: flex;
    align-items: center;
    gap: 6px;
    height: 28px;
    padding: 0 10px;
    font: inherit;
    font-size: 12.5px;
    color: var(--fg);
    background: var(--bg-chip);
    border: 1px solid var(--border);
    border-radius: 6px;
  }
  .action :global(svg) {
    color: var(--fg-muted);
  }
  .action:hover:not(:disabled) {
    border-color: var(--border-strong);
    background: var(--bg-hover);
  }
  .action:active:not(:disabled) {
    background: var(--bg-active);
  }
  .action:disabled {
    opacity: 0.45;
  }
  .spacer {
    flex: 1;
    align-self: stretch;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--fg-muted);
  }
  .progress {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    max-width: 100%;
    padding: 0 12px;
    font-size: 12px;
  }
  .progress :global(.spin) {
    flex: none;
  }
  .progress-text {
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
    font-variant-numeric: tabular-nums;
  }
  .cancel {
    flex: none;
    padding: 2px 8px;
    font: inherit;
    font-size: 12px;
    color: var(--fg);
    background: var(--bg-elevated);
    border: 1px solid var(--border);
    border-radius: 5px;
  }
  .cancel:hover {
    background: var(--bg-hover);
  }
  .spacer :global(.spin) {
    animation: spin 1s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  .search {
    flex: 0 1 260px;
    min-width: 140px;
    display: flex;
    align-items: center;
    gap: 6px;
    height: 30px;
    padding: 0 8px;
    color: var(--fg-muted);
    background: var(--bg-chip);
    border: 1px solid var(--border);
    border-radius: 7px;
    box-sizing: border-box;
  }
  .search:focus-within {
    border-color: var(--accent);
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--accent) 22%, transparent);
  }
  .search.disabled {
    opacity: 0.5;
  }
  .search input {
    flex: 1;
    min-width: 0;
    height: 100%;
    padding: 0;
    background: none;
    border: none;
    box-shadow: none;
  }
  .search input::-webkit-search-cancel-button {
    display: none;
  }
  .count {
    flex: none;
    padding: 0 5px;
    font-size: 11px;
    line-height: 16px;
    color: var(--fg-muted);
    background: var(--bg-active);
    border-radius: 8px;
    font-variant-numeric: tabular-nums;
  }
  .clear {
    display: flex;
    padding: 2px;
    color: var(--fg-muted);
    background: none;
    border: none;
    border-radius: 4px;
  }
  .clear:hover {
    background: var(--bg-active);
  }
  .icon {
    flex: none;
    display: flex;
    align-items: center;
    justify-content: center;
    width: 30px;
    height: 30px;
    color: var(--fg-muted);
    background: none;
    border: none;
    border-radius: 6px;
  }
  .update {
    flex: none;
    display: flex;
    align-items: center;
    gap: 5px;
    height: 26px;
    padding: 0 10px;
    font: inherit;
    font-size: 12px;
    font-weight: 600;
    color: #fff;
    background: var(--accent);
    border: none;
    border-radius: 13px;
  }
  .update:hover {
    background: var(--accent-hover);
  }
  .icon:hover {
    color: var(--fg);
    background: var(--bg-hover);
  }

  /* Narrow windows: drop labels before anything overflows. */
  @media (max-width: 1100px) {
    .action span {
      display: none;
    }
    .action {
      padding: 0 8px;
    }
  }
</style>
