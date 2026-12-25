<script lang="ts">
  // The repository and its current branch (with ahead/behind and any operation in progress).
  // Clicking lists the local branches; picking one switches to it, offering to stash local
  // changes in the way. It sits at the top of the sidebar, or in the toolbar while the sidebar
  // is hidden (`compact`).
  import { ChevronsUpDown, Database, GitBranch } from '@lucide/svelte';
  import * as actions from '../repo/actions';
  import type { RepoTab } from '../repo/repo.svelte';
  import { popup, type MenuEntry } from '../ui/menu';

  let { repo, compact = false }: { repo: RepoTab | null; compact?: boolean } = $props();

  const branch = $derived.by(() => {
    if (!repo) return '';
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

  function open(e: MouseEvent) {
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
    // Under the button, lined up with its left edge.
    const box = (e.currentTarget as HTMLElement).getBoundingClientRect();
    void popup(entries, { x: box.left, y: box.bottom + 4 });
  }
</script>

<button
  class="switcher"
  class:compact
  onclick={open}
  disabled={!repo}
  aria-haspopup="menu"
  title={repo ? `Switch branch${inProgress ? ` — ${inProgress}` : ''}` : 'Open a repository to switch branches'}
>
  {#if compact}<Database size={14} strokeWidth={1.8} />{:else}<span class="tile"><Database size={15} strokeWidth={1.8} /></span>{/if}
  <span class="names">
    {#if repo}
      <span class="repo-name">{repo.info.name}</span>
      {#if compact}<span class="sep">/</span>{/if}
      <span class="branch-name"><GitBranch size={12} strokeWidth={2} /><span class="ellipsis">{branch}</span></span>
    {:else}
      <span class="repo-name none">No repository</span>
      {#if !compact}<span class="branch-name"><span class="ellipsis">Open or clone one to start</span></span>{/if}
    {/if}
  </span>
  {#if counts}<span class="counts">{counts}</span>{/if}
  {#if inProgress}<span class="state">{inProgress}</span>{/if}
  <ChevronsUpDown size={13} class="chev" />
</button>

<style>
  /* In the sidebar: a flat row, like the items under it, with the repository over the branch. */
  .switcher {
    width: 100%;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 5px 8px 5px 6px;
    font: inherit;
    text-align: start;
    color: var(--fg);
    background: none;
    border: 1px solid transparent;
    border-radius: 8px;
    white-space: nowrap;
  }
  .switcher:hover:not(:disabled) {
    background: var(--bg-hover);
  }
  .switcher:active:not(:disabled) {
    background: var(--bg-active);
  }
  .switcher:disabled {
    cursor: default;
  }
  .switcher:disabled :global(.chev) {
    display: none;
  }
  .none {
    font-weight: 500;
    color: var(--fg-muted);
  }
  .switcher :global(svg) {
    flex: none;
    color: var(--fg-muted);
  }
  .switcher :global(.chev) {
    margin-inline-start: auto;
  }
  .tile {
    flex: none;
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    background: var(--bg-chip);
    border: 1px solid var(--border);
    border-radius: 7px;
    box-sizing: border-box;
  }
  .names {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .repo-name {
    font-weight: 600;
    line-height: 16px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .branch-name {
    display: flex;
    align-items: center;
    gap: 4px;
    min-width: 0;
    font-size: 11.5px;
    line-height: 15px;
    color: var(--fg-muted);
  }
  .branch-name :global(svg) {
    width: 11px;
    height: 11px;
  }
  .ellipsis {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  /* In the toolbar: one line, "repository / branch". */
  .compact {
    width: auto;
    max-width: 380px;
    height: 30px;
    padding: 0 10px;
    gap: 7px;
    background: var(--bg-chip);
    border-color: var(--border);
    border-radius: 7px;
  }
  .compact:hover:not(:disabled) {
    background: var(--bg-hover);
    border-color: var(--border-strong);
  }
  .compact .repo-name {
    font-weight: 500;
  }
  .compact .branch-name :global(svg) {
    width: 12px;
    height: 12px;
  }
  .compact .names {
    flex-direction: row;
    align-items: center;
    gap: 7px;
  }
  .compact .branch-name {
    font-size: inherit;
  }
  .sep {
    color: var(--fg-faint);
  }
  .counts,
  .state {
    flex: none;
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
    max-width: 40%;
    overflow: hidden;
    text-overflow: ellipsis;
    color: var(--status-conflict);
    background: color-mix(in srgb, var(--status-conflict) 16%, transparent);
  }
</style>
