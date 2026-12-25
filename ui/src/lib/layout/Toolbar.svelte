<script lang="ts">
  import { withShortcut } from '../accelerator';
  import { updates } from '../updates.svelte';
  import { acceleratorOf } from '../commands';
  // Main toolbar, one row across the window: the branch switcher (over the sidebar, or compact
  // when the sidebar is hidden), then git actions, progress, Quick Launch and settings. The
  // commit search is next to the view tabs.
  // Everything repository-related is disabled on a Repository Manager tab and while a git
  // operation runs.
  import {
    Archive,
    ArrowDown,
    ArrowDownUp,
    ArrowUp,
    CircleArrowDown,
    Command,
    LoaderCircle,
    Plus,
    RefreshCw,
    Settings,
    SquareTerminal,
  } from '@lucide/svelte';
  import type { Component } from 'svelte';
  import type { RepoTab } from '../repo/repo.svelte';
  import * as actions from '../repo/actions';
  import BranchSwitcher from './BranchSwitcher.svelte';

  interface Props {
    repo: RepoTab | null;
    onQuickLaunch: () => void;
    onSettings: () => void;
    onStash: () => void;
    /** The sidebar's width while it shows; the branch switcher then sits above it, and the
     *  actions start where the content does. Null: no sidebar, a compact switcher. */
    sidebarWidth: number | null;
  }
  let { repo, onQuickLaunch, onSettings, onStash, sidebarWidth }: Props = $props();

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
  {#if sidebarWidth !== null}
    <!-- Over the sidebar: as wide as it (plus its one-pixel divider), less the toolbar's padding and gap, so the actions line up with the content. -->
    <div class="lead" style:width="{sidebarWidth - 3}px"><BranchSwitcher {repo} /></div>
  {:else}
    <BranchSwitcher {repo} compact />
  {/if}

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
  .lead {
    flex: none;
    min-width: 0;
    display: flex;
    margin-inline-start: -6px;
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
