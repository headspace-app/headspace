<script lang="ts">
  // Repository sidebar: Local Changes, All Commits, then branches, remotes, tags, stashes,
  // submodules and worktrees. Clicking a ref selects its commit in the list.
  import {
    Archive,
    Check,
    ChevronDown,
    ChevronRight,
    FileDiff,
    Folder,
    FolderOpen,
    GitBranch,
    GitCommitHorizontal,
    Layers,
    Package,
    Tag,
  } from '@lucide/svelte';
  import type { Component, Snippet } from 'svelte';
  import { SvelteSet } from 'svelte/reactivity';
  import type { BranchRef, RemoteBranch, Stash } from '../ipc';
  import { confirmDanger } from '../ui/confirm';
  import { popup } from '../ui/menu';
  import { buildTree, type TreeNode } from '../tree';
  import { workspace } from '../workspace.svelte';
  import type { RepoTab } from './repo.svelte';

  let { repo }: { repo: RepoTab } = $props();

  let filter = $state('');
  const closedSections = new SvelteSet<string>();
  const closedFolders = new SvelteSet<string>();

  const q = $derived(filter.trim().toLowerCase());
  const match = (name: string) => !q || name.toLowerCase().includes(q);

  const branches = $derived(buildTree((repo.refs?.branches ?? []).filter((b) => match(b.name)), (b) => b.name));
  const remotes = $derived(
    (repo.refs?.remotes ?? []).map((r) => ({
      ...r,
      tree: buildTree(r.branches.filter((b) => match(b.fullName)), (b) => b.name),
    })),
  );
  const tags = $derived((repo.refs?.tags ?? []).filter((t) => match(t.name)));
  const stashes = $derived((repo.refs?.stashes ?? []).filter((s) => match(s.message)));
  const submodules = $derived((repo.refs?.submodules ?? []).filter((s) => match(s.name)));
  const worktrees = $derived((repo.refs?.worktrees ?? []).filter((w) => match(w.name)));

  const selectedOid = $derived(repo.view === 'commits' ? repo.selectedOid : null);

  function toggle(set: SvelteSet<string>, key: string) {
    if (set.has(key)) set.delete(key);
    else set.add(key);
  }
  // While filtering, everything that matches is shown.
  const sectionOpen = (key: string) => !!q || !closedSections.has(key);
  const folderOpen = (key: string) => !!q || !closedFolders.has(key);

  function stashMenu(s: Stash) {
    void popup([
      { label: 'Apply Stash', action: () => void repo.stashApply(s.index, false) },
      { label: 'Pop Stash', action: () => void repo.stashApply(s.index, true) },
      'separator',
      {
        label: 'Delete Stash…',
        action: async () => {
          if (await confirmDanger(`Delete the stash “${s.message}”? This can't be undone.`, 'Delete')) await repo.stashDrop(s.index);
        },
      },
    ]);
  }

  function joinPath(base: string, rel: string) {
    return rel.startsWith('/') ? rel : `${base.replace(/\/$/, '')}/${rel}`;
  }

  function counts(b: BranchRef): string {
    const parts = [];
    if (b.ahead) parts.push(`${b.ahead}↑`);
    if (b.behind) parts.push(`${b.behind}↓`);
    return parts.join(' ');
  }
</script>

{#snippet section(key: string, title: string, count: number, body: Snippet)}
  <div class="section">
    <button class="section-head" onclick={() => toggle(closedSections, key)}>
      {#if sectionOpen(key)}<ChevronDown size={12} />{:else}<ChevronRight size={12} />{/if}
      {title}
      {#if !sectionOpen(key) && count}<span class="count">{count}</span>{/if}
    </button>
    {#if sectionOpen(key)}{@render body()}{/if}
  </div>
{/snippet}

{#snippet item(depth: number, icon: Component, label: string, oid: string | null, opts: { current?: boolean; hint?: string; title?: string; onclick?: () => void; oncontext?: () => void })}
  {@const Icon = icon}
  <button
    class="item"
    class:selected={!!oid && oid === selectedOid}
    style:padding-left="{18 + depth * 14}px"
    title={opts.title ?? label}
    onclick={opts.onclick ?? (() => oid && void repo.selectOid(oid))}
    oncontextmenu={(e) => {
      if (!opts.oncontext) return;
      e.preventDefault();
      opts.oncontext();
    }}
  >
    {#if opts.current}<Check size={14} strokeWidth={3} class="current" />{:else}<Icon size={14} strokeWidth={1.6} />{/if}
    <span class="label" class:bold={opts.current}>{label}</span>
    {#if opts.hint}<span class="hint">{opts.hint}</span>{/if}
  </button>
{/snippet}

{#snippet folder(key: string, name: string, depth: number)}
  <button class="item" style:padding-left="{6 + depth * 14}px" onclick={() => toggle(closedFolders, key)}>
    {#if folderOpen(key)}<ChevronDown size={12} />{:else}<ChevronRight size={12} />{/if}
    {#if folderOpen(key)}<FolderOpen size={14} strokeWidth={1.6} />{:else}<Folder size={14} strokeWidth={1.6} />{/if}
    <span class="label">{name}</span>
  </button>
{/snippet}

{#snippet branchNodes(nodes: TreeNode<BranchRef>[], depth: number)}
  {#each nodes as n (n.path)}
    {#if n.kind === 'folder'}
      {@render folder(`b:${n.path}`, n.name, depth)}
      {#if folderOpen(`b:${n.path}`)}{@render branchNodes(n.children, depth + 1)}{/if}
    {:else}
      {@render item(depth, GitBranch, n.name, n.item.oid, {
        current: n.item.isHead,
        hint: counts(n.item) || (n.item.upstreamGone ? 'gone' : ''),
        title: n.item.upstream ? `${n.item.name} → ${n.item.upstream}` : n.item.name,
      })}
    {/if}
  {/each}
{/snippet}

{#snippet remoteNodes(remote: string, nodes: TreeNode<RemoteBranch>[], depth: number)}
  {#each nodes as n (n.path)}
    {#if n.kind === 'folder'}
      {@render folder(`r:${remote}/${n.path}`, n.name, depth)}
      {#if folderOpen(`r:${remote}/${n.path}`)}{@render remoteNodes(remote, n.children, depth + 1)}{/if}
    {:else}
      {@render item(depth, GitBranch, n.name, n.item.oid, { title: n.item.fullName })}
    {/if}
  {/each}
{/snippet}

<div class="repo-sidebar">
  <div class="repo-name" title={repo.info.path}>{repo.info.name}</div>

  <button class="view" class:active={repo.view === 'changes'} onclick={() => (repo.view = 'changes')}>
    <FileDiff size={15} strokeWidth={1.6} /> Local Changes {#if repo.changeCount}({repo.changeCount.toLocaleString()}){/if}
  </button>
  <button class="view" class:active={repo.view === 'commits'} onclick={() => (repo.view = 'commits')}>
    <GitCommitHorizontal size={15} strokeWidth={1.6} /> All Commits
  </button>

  <input class="filter" type="search" placeholder="Filter" bind:value={filter} />

  {#if repo.error}<p class="error">{repo.error}</p>{/if}

  {#snippet branchBody()}
    {#if branches.length}{@render branchNodes(branches, 0)}{:else}<div class="none">{q ? 'No matches' : 'No branches yet'}</div>{/if}
  {/snippet}
  {@render section('branches', 'Branches', repo.refs?.branches.length ?? 0, branchBody)}

  {#if remotes.length}
    {#snippet remoteBody()}
      {#each remotes as r (r.name)}
        {@render folder(`remote:${r.name}`, r.name, 0)}
        {#if folderOpen(`remote:${r.name}`)}{@render remoteNodes(r.name, r.tree, 1)}{/if}
      {/each}
    {/snippet}
    {@render section('remotes', 'Remotes', remotes.length, remoteBody)}
  {/if}

  {#if tags.length}
    {#snippet tagBody()}
      {#each tags as t (t.name)}{@render item(0, Tag, t.name, t.oid, {})}{/each}
    {/snippet}
    {@render section('tags', 'Tags', tags.length, tagBody)}
  {/if}

  {#if stashes.length}
    {#snippet stashBody()}
      {#each stashes as s (s.oid)}{@render item(0, Archive, s.message, s.oid, {
        title: `stash@{${s.index}}: ${s.message}`,
        onclick: () => void repo.showCommit(s.oid),
        oncontext: () => stashMenu(s),
      })}{/each}
    {/snippet}
    {@render section('stashes', 'Stashes', stashes.length, stashBody)}
  {/if}

  {#if submodules.length}
    {#snippet subBody()}
      {#each submodules as s (s.path)}
        {@render item(0, Package, s.name, null, {
          title: `Open ${s.path}`,
          onclick: () => void workspace.openRepository(joinPath(repo.info.path, s.path)),
        })}
      {/each}
    {/snippet}
    {@render section('submodules', 'Submodules', submodules.length, subBody)}
  {/if}

  {#if worktrees.length}
    {#snippet wtBody()}
      {#each worktrees as w (w.path)}
        {@render item(0, Layers, w.name, null, { title: `Open ${w.path}`, onclick: () => void workspace.openRepository(w.path) })}
      {/each}
    {/snippet}
    {@render section('worktrees', 'Worktrees', worktrees.length, wtBody)}
  {/if}

</div>

<style>
  .repo-sidebar {
    display: flex;
    flex-direction: column;
  }
  .repo-name {
    padding: 0 8px 6px;
    font-size: 15px;
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .view {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 28px;
    padding: 0 10px;
    font: inherit;
    font-size: 14px;
    color: var(--fg);
    text-align: left;
    background: none;
    border: none;
    border-radius: 6px;
  }
  .view:hover {
    background: var(--bg-hover);
  }
  .view.active {
    background: var(--bg-active);
  }
  .filter {
    margin: 10px 2px 6px;
  }
  .section {
    margin-top: 6px;
  }
  .section-head {
    display: flex;
    align-items: center;
    gap: 4px;
    width: 100%;
    height: 26px;
    padding: 0 4px;
    font: inherit;
    font-weight: 600;
    color: var(--fg-muted);
    text-align: left;
    background: none;
    border: none;
  }
  .count {
    margin-left: auto;
    font-weight: 400;
    font-size: 12px;
  }
  .item {
    display: flex;
    align-items: center;
    gap: 6px;
    width: 100%;
    height: 26px;
    padding-right: 8px;
    font: inherit;
    color: var(--fg);
    text-align: left;
    background: none;
    border: none;
    border-radius: 6px;
  }
  .item:hover {
    background: var(--bg-hover);
  }
  .item.selected {
    background: var(--bg-active);
  }
  .item :global(svg) {
    flex: none;
    color: var(--fg-muted);
  }
  .item :global(.current) {
    color: var(--fg);
  }
  .label {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .bold {
    font-weight: 600;
  }
  .hint {
    flex: none;
    font-size: 12px;
    color: var(--fg-muted);
    font-variant-numeric: tabular-nums;
  }
  .none {
    padding: 2px 22px;
    font-size: 12px;
    color: var(--fg-faint);
  }
  .error {
    margin: 6px;
    font-size: 12px;
    color: var(--danger);
  }
</style>
