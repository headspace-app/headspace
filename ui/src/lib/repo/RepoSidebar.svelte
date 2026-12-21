<script lang="ts">
  // Repository sidebar: the working copy's changes, local branches, Remotes (each remote
  // collapsible, with its branches), tags, stashes, submodules, worktrees and Git LFS
  // patterns. Clicking a ref
  // selects its commit in the list. The toolbar search filters the refs.
  import {
    Archive,
    Check,
    ChevronDown,
    ChevronRight,
    CirclePlus,
    FileDiff,
    Folder,
    FolderOpen,
    GitBranch,
    Cloud,
    Ellipsis,
    HardDrive,
    Layers,
    Package,
    Tag,
    Workflow,
  } from '@lucide/svelte';
  import type { Component, Snippet } from 'svelte';
  import { SvelteSet } from 'svelte/reactivity';
  import type { BranchRef, RemoteBranch, Stash } from '../ipc';
  import { confirmDanger } from '../ui/confirm';
  import { popup } from '../ui/menu';
  import { buildTree, type TreeNode } from '../tree';
  import * as actions from './actions';
  import * as linked from './linked';
  import type { RepoTab } from './repo.svelte';

  let { repo }: { repo: RepoTab } = $props();

  const closedSections = new SvelteSet<string>();
  const closedFolders = new SvelteSet<string>();

  const q = $derived(repo.filter.trim().toLowerCase());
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
  const worktrees = $derived((repo.refs?.worktrees ?? []).filter((w) => match(`${w.name} ${w.branch ?? ''}`)));
  const lfsPatterns = $derived((repo.lfs?.patterns ?? []).filter(match));
  const bare = $derived(repo.info.bare);

  /** Open a menu under a section header's button. */
  function menuAt(e: MouseEvent, open: (at: { x: number; y: number }) => void) {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    open({ x: r.left, y: r.bottom + 4 });
  }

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

  function counts(b: BranchRef): string {
    const parts = [];
    if (b.ahead) parts.push(`${b.ahead}↑`);
    if (b.behind) parts.push(`${b.behind}↓`);
    return parts.join(' ');
  }
</script>

{#snippet section(key: string, title: string, count: number, body: Snippet, extra?: Snippet)}
  <div class="section">
    <div class="section-head">
      <button class="section-toggle" onclick={() => toggle(closedSections, key)}>
        <span class="section-title">{title}</span>
        {#if !sectionOpen(key) && count}<span class="count">{count}</span>{/if}
        <span class="chev">{#if sectionOpen(key)}<ChevronDown size={12} />{:else}<ChevronRight size={12} />{/if}</span>
      </button>
      {#if extra}{@render extra()}{/if}
    </div>
    {#if sectionOpen(key)}{@render body()}{/if}
  </div>
{/snippet}

{#snippet item(depth: number, icon: Component, label: string, oid: string | null, opts: { current?: boolean; hint?: string; title?: string; onclick?: () => void; oncontext?: () => void; ondblclick?: () => void })}
  {@const Icon = icon}
  <button
    class="item"
    class:selected={!!oid && oid === selectedOid}
    class:current={opts.current}
    style:padding-left="{8 + depth * 14}px"
    title={opts.title ?? label}
    onclick={opts.onclick ?? (() => oid && void repo.selectOid(oid))}
    ondblclick={opts.ondblclick}
    oncontextmenu={(e) => {
      if (!opts.oncontext) return;
      e.preventDefault();
      opts.oncontext();
    }}
  >
    <Icon size={14} strokeWidth={1.7} />
    <span class="label">{label}</span>
    {#if opts.hint}<span class="hint">{opts.hint}</span>{/if}
    {#if opts.current}<Check size={14} strokeWidth={2.4} class="check" />{/if}
  </button>
{/snippet}

{#snippet folder(key: string, name: string, depth: number)}
  <button class="item" style:padding-left="{8 + depth * 14}px" onclick={() => toggle(closedFolders, key)}>
    {#if folderOpen(key)}<FolderOpen size={14} strokeWidth={1.7} />{:else}<Folder size={14} strokeWidth={1.7} />{/if}
    <span class="label">{name}</span>
    <span class="chev">{#if folderOpen(key)}<ChevronDown size={12} />{:else}<ChevronRight size={12} />{/if}</span>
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
        oncontext: () => actions.branchMenu(repo, n.item),
        ondblclick: () => !n.item.isHead && void actions.checkout(repo, n.item.name),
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
      {@render item(depth, GitBranch, n.name, n.item.oid, {
        title: n.item.fullName,
        oncontext: () => actions.remoteBranchMenu(repo, n.item),
        ondblclick: () => void actions.checkoutRemote(repo, n.item),
      })}
    {/if}
  {/each}
{/snippet}

<div class="repo-sidebar">
  {#snippet workingBody()}
    <button class="item" class:selected={repo.view === 'changes'} onclick={() => (repo.view = 'changes')}>
      <FileDiff size={14} strokeWidth={1.7} />
      <span class="label">Changes{#if repo.changeCount} ({repo.changeCount.toLocaleString()} {repo.changeCount === 1 ? 'file' : 'files'}){/if}</span>
      {#if repo.changeCount}<span class="badge">{repo.changeCount.toLocaleString()}</span>{/if}
    </button>
  {/snippet}
  {@render section('working', 'Working Copy', repo.changeCount, workingBody)}

  {#if repo.error}<p class="error">{repo.error}</p>{/if}

  {#snippet branchBody()}
    {#if branches.length}{@render branchNodes(branches, 0)}{:else}<div class="none">{q ? 'No matches' : 'No branches yet'}</div>{/if}
  {/snippet}
  {#snippet newBranch()}
    <button class="head-action" title={repo.flow ? 'Git Flow' : 'Set Up Git Flow'} disabled={repo.busy || repo.info.head.unborn} onclick={(e) => menuAt(e, (at) => linked.flowMenu(repo, at))}
      ><Workflow size={14} strokeWidth={1.7} /></button
    >
    <button class="head-action" title="New Branch" disabled={repo.busy || repo.info.head.unborn} onclick={() => actions.newBranch(repo)}
      ><CirclePlus size={14} strokeWidth={1.7} /></button
    >
  {/snippet}
  {@render section('branches', 'Local Branches', repo.refs?.branches.length ?? 0, branchBody, newBranch)}

  {#snippet remotesBody()}
    {#each remotes as r (r.name)}
      {@const key = `remote:${r.name}`}
      <button
        class="item remote"
        style:padding-left="8px"
        title={r.url ?? r.name}
        onclick={() => toggle(closedFolders, key)}
        oncontextmenu={(e) => {
          e.preventDefault();
          actions.remoteMenu(repo, r);
        }}
      >
        <Cloud size={14} strokeWidth={1.7} />
        <span class="label">{r.name}</span>
        <span class="chev">{#if folderOpen(key)}<ChevronDown size={12} />{:else}<ChevronRight size={12} />{/if}</span>
      </button>
      {#if folderOpen(key)}
        {#if r.tree.length}{@render remoteNodes(r.name, r.tree, 1)}{:else}<div class="none nested">{q ? 'No matches' : 'No branches — fetch or push one'}</div>{/if}
      {/if}
    {:else}
      {@render item(0, CirclePlus, 'Add Remote…', null, { onclick: () => void actions.addRemote(repo) })}
    {/each}
  {/snippet}
  {#snippet remotesActions()}
    <button class="head-action" title="Add Remote" disabled={repo.busy} onclick={() => actions.addRemote(repo)}><CirclePlus size={14} strokeWidth={1.7} /></button>
  {/snippet}
  {@render section('remotes', 'Remotes', remotes.length, remotesBody, remotesActions)}

  {#if tags.length}
    {#snippet tagBody()}
      {#each tags as t (t.name)}{@render item(0, Tag, t.name, t.oid, { oncontext: () => actions.tagMenu(repo, t.name, t.oid) })}{/each}
    {/snippet}
    {@render section('tags', 'Tags', tags.length, tagBody)}
  {/if}

  {#if stashes.length}
    {#snippet stashBody()}
      {#each stashes as s (s.oid)}{@render item(0, Archive, `Stash @{${s.index}}: ${s.message}`, s.oid, {
        title: `stash@{${s.index}}: ${s.message}`,
        onclick: () => void repo.showCommit(s.oid),
        oncontext: () => stashMenu(s),
      })}{/each}
    {/snippet}
    {@render section('stashes', 'Stashes', stashes.length, stashBody)}
  {/if}

  {#snippet subBody()}
    {#each submodules as s (s.path)}
      {@render item(0, Package, s.name, null, {
        hint: linked.SUBMODULE_HINTS[s.state],
        title: `${s.path}: ${linked.SUBMODULE_TITLES[s.state]}. Double-click to open.`,
        ondblclick: () => void linked.openSubmodule(repo, s),
        onclick: () => {},
        oncontext: () => linked.submoduleMenu(repo, s),
      })}
    {:else}
      {#if q}<div class="none">No matches</div>{:else}{@render item(0, CirclePlus, 'Add Submodule…', null, { onclick: () => void linked.addSubmodule(repo) })}{/if}
    {/each}
  {/snippet}
  {#snippet subActions()}
    <button class="head-action" title="Add Submodule" disabled={repo.busy || bare} onclick={() => linked.addSubmodule(repo)}><CirclePlus size={14} strokeWidth={1.7} /></button>
  {/snippet}
  {#if !bare}{@render section('submodules', 'Submodules', submodules.length, subBody, subActions)}{/if}

  {#snippet wtBody()}
    {#each worktrees as w (w.path)}
      {@render item(0, Layers, w.name, null, {
        hint: w.missing ? 'missing' : [w.branch ?? 'detached', w.locked ? 'locked' : ''].filter(Boolean).join(' · '),
        title: `${w.path}${w.missing ? ' (folder missing)' : ''}. Double-click to open.`,
        ondblclick: () => void linked.openWorktree(repo, w),
        onclick: () => {},
        oncontext: () => linked.worktreeMenu(repo, w),
      })}
    {:else}
      {#if q}<div class="none">No matches</div>{:else}{@render item(0, CirclePlus, 'Add Worktree…', null, { onclick: () => void linked.addWorktree(repo) })}{/if}
    {/each}
  {/snippet}
  {#snippet wtActions()}
    <button class="head-action" title="Add Worktree" disabled={repo.busy || repo.info.head.unborn} onclick={() => linked.addWorktree(repo)}><CirclePlus size={14} strokeWidth={1.7} /></button>
  {/snippet}
  {@render section('worktrees', 'Worktrees', worktrees.length, wtBody, wtActions)}

  {#if lfsPatterns.length}
    {#snippet lfsBody()}
      {#each lfsPatterns as p (p)}
        {@render item(0, HardDrive, p, null, { title: `${p}: stored with Git LFS`, onclick: () => {}, oncontext: () => linked.lfsPatternMenu(repo, p) })}
      {/each}
    {/snippet}
    {#snippet lfsActions()}
      <button class="head-action" title="Git LFS" disabled={repo.busy} onclick={(e) => menuAt(e, (at) => linked.lfsMenu(repo, at))}><Ellipsis size={14} strokeWidth={1.7} /></button>
    {/snippet}
    {@render section('lfs', 'Git LFS', lfsPatterns.length, lfsBody, lfsActions)}
  {/if}
</div>

<style>
  .repo-sidebar {
    display: flex;
    flex-direction: column;
  }
  .section {
    margin-top: 10px;
  }
  .section:first-child {
    margin-top: 4px;
  }
  .section-head {
    display: flex;
    align-items: center;
    padding-right: 4px;
  }
  .section-toggle {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 6px;
    height: 26px;
    padding: 0 6px;
    font: inherit;
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.6px;
    text-transform: uppercase;
    color: var(--fg-muted);
    text-align: left;
    background: none;
    border: none;
  }
  .section-title {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .section-toggle .chev {
    margin-left: auto;
    display: flex;
    opacity: 0;
  }
  .section-head:hover .chev {
    opacity: 1;
  }
  .count {
    font-weight: 500;
    letter-spacing: 0;
    color: var(--fg-faint);
  }
  .head-action {
    display: flex;
    padding: 3px;
    color: var(--fg-muted);
    background: none;
    border: none;
    border-radius: 5px;
  }
  .head-action:hover:not(:disabled) {
    color: var(--fg);
    background: var(--bg-hover);
  }
  .head-action:disabled {
    opacity: 0.5;
  }
  .item {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    height: 27px;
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
  .item.current {
    background: color-mix(in srgb, var(--accent) 10%, transparent);
  }
  .item :global(svg) {
    flex: none;
    color: var(--fg-muted);
  }
  .item :global(.check) {
    color: var(--accent);
  }
  .item .chev {
    display: flex;
    color: var(--fg-faint);
  }
  .label {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .current .label {
    font-weight: 500;
  }
  .hint {
    flex: none;
    font-size: 11.5px;
    color: var(--fg-muted);
    font-variant-numeric: tabular-nums;
  }
  .badge {
    flex: none;
    min-width: 18px;
    padding: 0 6px;
    font-size: 11px;
    font-weight: 600;
    line-height: 18px;
    text-align: center;
    color: #fff;
    background: var(--status-added);
    border-radius: 9px;
    box-sizing: border-box;
    font-variant-numeric: tabular-nums;
  }
  .none {
    padding: 2px 30px;
    font-size: 12px;
    color: var(--fg-faint);
  }
  .none.nested {
    padding-left: 44px;
  }
  .error {
    margin: 6px;
    font-size: 12px;
    color: var(--danger);
  }
</style>
