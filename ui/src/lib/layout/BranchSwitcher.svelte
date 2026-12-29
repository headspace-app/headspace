<script lang="ts">
  // The repository and its current branch (with ahead/behind and any operation in progress).
  // Clicking lists the local branches; picking one switches to it, offering to stash local
  // changes in the way. It is the toolbar's title.
  import { ChevronDown, GitBranch } from '@lucide/svelte';
  import * as actions from '../repo/actions';
  import type { RepoTab } from '../repo/repo.svelte';
  import { popup, type MenuEntry } from '../ui/menu';

  let { repo, onopenother }: { repo: RepoTab | null; onopenother: () => void } = $props();

  const branch = $derived.by(() => {
    if (!repo) return '';
    const h = repo.info.head;
    if (h.unborn) return `${h.branch ?? 'main'} (no commits)`;
    if (h.detached) return `detached ${h.oid?.slice(0, 7) ?? ''}`;
    return h.branch ?? '';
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
    entries.push('separator', { label: 'New Branch…', enabled: !r.busy && !r.info.head.unborn, action: () => void actions.newBranch(r) }, 'separator', { label: 'Open Another Repository…', action: onopenother });
    // Under the button, lined up with its left edge.
    const box = (e.currentTarget as HTMLElement).getBoundingClientRect();
    void popup(entries, { x: box.left, y: box.bottom + 4 });
  }
</script>

{#if repo}
  <button class="switcher" onclick={open} aria-haspopup="menu" title="Switch branch{inProgress ? ` — ${inProgress}` : ''}">
    <span class="names">
      <span class="repo-name">{repo.info.name}</span>
      <span class="branch-name"><GitBranch size={12} strokeWidth={2} /><span class="ellipsis">{branch}</span></span>
    </span>
    {#if inProgress}<span class="state">{inProgress}</span>{/if}
    <ChevronDown size={14} />
  </button>
{:else}
  <span class="switcher" data-tauri-drag-region><span class="repo-name">Repository Manager</span></span>
{/if}

<style>
  .switcher {
    flex: 0 0.3 auto;
    min-width: 90px;
    max-width: 320px;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 4px 8px;
    font: inherit;
    text-align: start;
    color: var(--fg);
    background: none;
    border: none;
    border-radius: 8px;
    white-space: nowrap;
    box-sizing: border-box;
  }
  button.switcher:hover {
    background: var(--bg-hover);
  }
  button.switcher:active {
    background: var(--bg-active);
  }
  .switcher :global(svg) {
    flex: none;
    color: var(--fg-muted);
  }
  .names {
    flex: 0 1 auto;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .repo-name {
    font-size: 14px;
    font-weight: 600;
    line-height: 18px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .branch-name {
    display: flex;
    align-items: center;
    gap: 4px;
    min-width: 0;
    font-size: 12px;
    line-height: 16px;
    color: var(--fg-muted);
  }
  .ellipsis {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .state {
    flex: 0 1 auto;
    min-width: 0;
    padding: 1px 6px;
    font-size: 11px;
    overflow: hidden;
    text-overflow: ellipsis;
    color: var(--status-conflict);
    background: color-mix(in srgb, var(--status-conflict) 16%, transparent);
    border-radius: 5px;
  }
  /* Narrow windows: the banner over the content says it too. */
  @media (max-width: 1040px) {
    .state {
      display: none;
    }
  }
</style>
