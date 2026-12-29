<script lang="ts">
  // Repository sidebar: the views (Changes, History, Pull Requests, …), then local branches,
  // Remotes (each remote collapsible, with its branches), submodules, worktrees, and, when
  // there are any, tags, stashes and Git LFS patterns and locked files. Clicking a ref selects its commit in the list.
  import {
    Archive,
    Check,
    ChevronDown,
    ChevronRight,
    CirclePlus,
    FileDiff,
    Folder,
    FolderOpen,
    FolderTree,
    GitBranch,
    GitFork,
    GitPullRequest,
    History,
    Cloud,
    Ellipsis,
    HardDrive,
    Layers,
    Lock,
    Package,
    Pin,
    Tag,
    Users,
    Workflow,
  } from '@lucide/svelte';
  import type { Component, Snippet } from 'svelte';
  import { withShortcut } from '../accelerator';
  import { acceleratorOf } from '../commands';
  import { SvelteSet } from 'svelte/reactivity';
  import type { BranchRef, PullSummary, RemoteBranch, Stash } from '../ipc';
  import { relativeTime } from '../format';
  import PullIcon from '../pulls/PullIcon.svelte';
  import { confirmDanger } from '../ui/confirm';
  import { popup } from '../ui/menu';
  import { buildTree, byName, type TreeNode } from '../tree';
  import * as actions from './actions';
  import * as linked from './linked';
  import type { RepoTab, RepoView } from './repo.svelte';
  import { sectionOpen, toggleSection } from './sections.svelte';

  type At = { x: number; y: number };
  interface ItemOpts {
    current?: boolean;
    hint?: string;
    pull?: PullSummary | null;
    title?: string;
    onclick?: () => void;
    oncontext?: () => void;
    ondblclick?: () => void;
    /** Opens the item's menu (at a point, or at the pointer); adds the ⋯ button. */
    menu?: (at?: At) => void;
  }

  let { repo }: { repo: RepoTab } = $props();

  const views: { id: RepoView; label: string; icon: Component; command?: string }[] = [
    { id: 'changes', label: 'Changes', icon: FileDiff, command: 'show-changes' },
    { id: 'commits', label: 'History', icon: History, command: 'show-history' },
    { id: 'pulls', label: 'Pull Requests', icon: GitPullRequest },
    { id: 'branches', label: 'Branches', icon: GitFork },
    { id: 'tree', label: 'Files', icon: FolderTree },
    { id: 'contributors', label: 'Contributors', icon: Users },
  ];

  const closedFolders = new SvelteSet<string>();

  // Pinned branches first (flat, by name), then the rest as a tree, alphabetical at every level.
  const localRef = (b: BranchRef) => `refs/heads/${b.name}`;
  const remoteRef = (b: RemoteBranch) => `refs/remotes/${b.fullName}`;
  const localShown = $derived(repo.refs?.branches ?? []);
  const pinnedLocal = $derived(localShown.filter((b) => repo.isPinned(localRef(b))).sort((a, b) => byName(a.name, b.name)));
  const branches = $derived(
    buildTree(
      localShown.filter((b) => !repo.isPinned(localRef(b))),
      (b) => b.name,
      false,
      true,
    ),
  );
  const remotes = $derived(
    (repo.refs?.remotes ?? []).map((r) => {
      const shown = r.branches;
      return {
        ...r,
        pinned: shown.filter((b) => repo.isPinned(remoteRef(b))).sort((a, b) => byName(a.name, b.name)),
        tree: buildTree(
          shown.filter((b) => !repo.isPinned(remoteRef(b))),
          (b) => b.name,
          false,
          true,
        ),
      };
    }),
  );
  const tags = $derived(repo.refs?.tags ?? []);
  const stashes = $derived(repo.refs?.stashes ?? []);
  const submodules = $derived(repo.refs?.submodules ?? []);
  const worktrees = $derived(repo.refs?.worktrees ?? []);
  const lfsPatterns = $derived(repo.lfs?.patterns ?? []);
  const lfsLocks = $derived(repo.lfsLocks ?? []);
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
  const folderOpen = (key: string) => !closedFolders.has(key);

  function stashMenu(s: Stash, at?: { x: number; y: number }) {
    void popup([
      { label: 'Apply Stash', action: () => void repo.stashApply(s, false) },
      { label: 'Pop Stash', action: () => void repo.stashApply(s, true) },
      'separator',
      {
        label: 'Delete Stash…',
        action: async () => {
          if (await confirmDanger(`Delete the stash “${s.message}”? This can't be undone.`, 'Delete')) await repo.stashDrop(s);
        },
      },
    ], at);
  }

  // ---- Dragging a branch onto another (pointer events: HTML drag and drop is taken over by
  // the window's file drop on Windows).
  type Drag = { src: actions.DragBranch; id: string; x0: number; y0: number; x: number; y: number; moved: boolean; over: string | null };
  let drag = $state<Drag | null>(null);
  /** Every branch by ref name, for finding what a drag is over. */
  const targets = $derived(
    new Map<string, actions.DragBranch>([
      ...(repo.refs?.branches ?? []).map((b): [string, actions.DragBranch] => [localRef(b), { kind: 'local', branch: b }]),
      ...(repo.refs?.remotes ?? []).flatMap((r) => r.branches.map((b): [string, actions.DragBranch] => [remoteRef(b), { kind: 'remote', branch: b }])),
    ]),
  );
  let swallowClick = false;

  function dragStart(e: PointerEvent, id: string, src: actions.DragBranch) {
    if (e.button !== 0 || (e.target as HTMLElement).closest('.more') || repo.busy) return;
    drag = { src, id, x0: e.clientX, y0: e.clientY, x: e.clientX, y: e.clientY, moved: false, over: null };
    window.addEventListener('pointermove', dragMove);
    window.addEventListener('pointerup', dragEnd, { once: true });
    window.addEventListener('keydown', dragKey);
  }

  function dragMove(e: PointerEvent) {
    if (!drag) return;
    drag.x = e.clientX;
    drag.y = e.clientY;
    if (!drag.moved && Math.hypot(e.clientX - drag.x0, e.clientY - drag.y0) < 5) return;
    drag.moved = true;
    const row = document.elementFromPoint(e.clientX, e.clientY)?.closest<HTMLElement>('[data-branch]');
    const over = row?.dataset.branch ?? null;
    const dst = over && over !== drag.id ? targets.get(over) : undefined;
    drag.over = dst && actions.dropEntries(repo, drag.src, dst).length ? over : null;
  }

  function dragStop() {
    window.removeEventListener('pointermove', dragMove);
    window.removeEventListener('pointerup', dragEnd);
    window.removeEventListener('keydown', dragKey);
    drag = null;
  }

  function dragEnd(e: PointerEvent) {
    const d = drag;
    dragStop();
    if (!d?.moved) return;
    // The click that ends a drag shouldn't also select the branch under the pointer.
    swallowClick = true;
    setTimeout(() => (swallowClick = false));
    const dst = d.over && targets.get(d.over);
    if (dst) void popup(actions.dropEntries(repo, d.src, dst), { x: e.clientX, y: e.clientY });
  }

  function dragKey(e: KeyboardEvent) {
    if (e.key === 'Escape') dragStop();
  }

  $effect(() => dragStop);

  function counts(b: BranchRef): string {
    const parts = [];
    if (b.ahead) parts.push(`↑${b.ahead}`);
    if (b.behind) parts.push(`↓${b.behind}`);
    return parts.join(' ');
  }
</script>

{#snippet section(key: string, title: string, count: number, body: Snippet, extra?: Snippet)}
  <div class="section">
    <div class="section-head" class:has-extra={!!extra}>
      <button class="section-toggle" aria-expanded={sectionOpen(key)} onclick={() => toggleSection(key)}>
        <span class="section-title">{title}</span>
        <span class="chev" class:open={sectionOpen(key)}>{#if sectionOpen(key)}<ChevronDown size={12} />{:else}<ChevronRight size={12} />{/if}</span>
        {#if !sectionOpen(key) && count}<span class="count">{count}</span>{/if}
      </button>
      {#if extra}<span class="extra">{@render extra()}</span>{/if}
    </div>
    {#if sectionOpen(key)}{@render body()}{/if}
  </div>
{/snippet}

<!-- An item with a menu: the ⋯ button on hover opens the same menu as a right-click. Branches
     use branchRow, which adds dragging. -->
{#snippet item(depth: number, icon: Component, label: string, oid: string | null, opts: ItemOpts)}
  {#if opts.menu}
    {@const menu = opts.menu}
    <div class="row" role="presentation">
      {@render itemButton(depth, icon, label, oid, { ...opts, oncontext: opts.oncontext ?? (() => menu()) })}
      <button class="more" title="Actions" aria-label="Actions for {label}" onclick={(e) => menuAt(e, (at) => menu(at))}><Ellipsis size={14} strokeWidth={1.7} /></button>
    </div>
  {:else}
    {@render itemButton(depth, icon, label, oid, opts)}
  {/if}
{/snippet}

{#snippet itemButton(depth: number, icon: Component, label: string, oid: string | null, opts: ItemOpts)}
  {@const Icon = icon}
  <button
    class="item"
    class:selected={!!oid && oid === selectedOid}
    class:current={opts.current}
    style:padding-left="{10 + depth * 14}px"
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
    {#if opts.pull}<span class="pr"><PullIcon pull={opts.pull} size={12} />#{opts.pull.number}</span>{/if}
    {#if opts.hint}<span class="hint">{opts.hint}</span>{/if}
    {#if opts.current}<Check size={14} strokeWidth={2.4} class="check" />{/if}
  </button>
{/snippet}

<!-- A branch: the item plus a ⋯ button on hover that opens the same menu as a right-click. -->
{#snippet branchRow(depth: number, label: string, oid: string, ref: string, opts: { current?: boolean; hint?: string; title: string; pull: PullSummary | null; menu: (at?: { x: number; y: number }) => void; ondblclick: () => void; drag: actions.DragBranch })}
  {@const hidden = repo.isHidden(ref)}
  {@const pullText = opts.pull ? `\nPull request #${opts.pull.number}: ${opts.pull.title}` : ''}
  <div
    class="row"
    class:dim={hidden}
    class:drop={drag?.over === ref}
    class:dragged={drag?.moved && drag.id === ref}
    data-branch={ref}
    role="presentation"
    onpointerdown={(e) => dragStart(e, ref, opts.drag)}
    onclickcapture={(e) => swallowClick && (e.stopPropagation(), e.preventDefault())}
  >
    {@render itemButton(depth, repo.isPinned(ref) ? Pin : GitBranch, label, oid, {
      current: opts.current,
      hint: [opts.hint, hidden ? 'hidden' : ''].filter(Boolean).join(' · '),
      pull: opts.pull,
      title: (hidden ? `${opts.title} (hidden in the commit list)` : opts.title) + pullText,
      // A hidden branch's commit may not be in the list: show it on its own then.
      onclick: async () => {
        if (!(await repo.selectOid(oid))) await repo.showCommit(oid);
      },
      oncontext: () => opts.menu(),
      ondblclick: opts.ondblclick,
    })}
    <button class="more" title="Actions" aria-label="Actions for {label}" onclick={(e) => menuAt(e, (at) => opts.menu(at))}><Ellipsis size={14} strokeWidth={1.7} /></button>
  </div>
{/snippet}

{#snippet localBranch(b: BranchRef, label: string, depth: number)}
  {@render branchRow(depth, label, b.oid, localRef(b), {
    current: b.isHead,
    hint: counts(b) || (b.upstreamGone ? 'gone' : ''),
    title: b.upstream ? `${b.name} → ${b.upstream}` : b.name,
    pull: b.upstreamGone ? null : (repo.pullFor(b.upstream)?.pull ?? null),
    menu: (at) => actions.branchMenu(repo, b, at),
    ondblclick: () => !b.isHead && void actions.checkout(repo, b.name),
    drag: { kind: 'local', branch: b },
  })}
{/snippet}

{#snippet remoteBranch(b: RemoteBranch, label: string, depth: number)}
  {@render branchRow(depth, label, b.oid, remoteRef(b), {
    title: b.fullName,
    pull: repo.pullFor(b.fullName)?.pull ?? null,
    menu: (at) => actions.remoteBranchMenu(repo, b, at),
    ondblclick: () => void actions.checkoutRemote(repo, b),
    drag: { kind: 'remote', branch: b },
  })}
{/snippet}

{#snippet folder(key: string, name: string, depth: number)}
  <button class="item" style:padding-left="{10 + depth * 14}px" aria-expanded={folderOpen(key)} onclick={() => toggle(closedFolders, key)}>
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
      {@render localBranch(n.item, n.name, depth)}
    {/if}
  {/each}
{/snippet}

{#snippet remoteNodes(remote: string, nodes: TreeNode<RemoteBranch>[], depth: number)}
  {#each nodes as n (n.path)}
    {#if n.kind === 'folder'}
      {@render folder(`r:${remote}/${n.path}`, n.name, depth)}
      {#if folderOpen(`r:${remote}/${n.path}`)}{@render remoteNodes(remote, n.children, depth + 1)}{/if}
    {:else}
      {@render remoteBranch(n.item, n.name, depth)}
    {/if}
  {/each}
{/snippet}

{#if drag?.moved}
  <div class="drag-label" style:left="{drag.x + 12}px" style:top="{drag.y + 10}px">
    <GitBranch size={13} strokeWidth={1.7} />{drag.src.kind === 'local' ? drag.src.branch.name : drag.src.branch.fullName}
  </div>
{/if}

<div class="repo-sidebar" class:dragging={drag?.moved}>
  <nav class="views" aria-label="Views">
    {#each views as v (v.id)}
      {@const Icon = v.icon}
      <button
        class="item view"
        class:selected={repo.view === v.id}
        aria-current={repo.view === v.id ? 'page' : undefined}
        title={v.command ? withShortcut(v.label, acceleratorOf(v.command)) : v.label}
        onclick={() => (repo.view = v.id)}
      >
        <Icon size={16} strokeWidth={1.7} />
        <span class="label">{v.label}</span>
        {#if v.id === 'changes' && repo.changeCount}<span class="hint" title="Changed files">{repo.changeCount.toLocaleString()}</span>{/if}
      </button>
    {/each}
  </nav>

  {#if repo.error}<p class="error">{repo.error}</p>{/if}

  {#snippet branchBody()}
    {#each pinnedLocal as b (b.name)}{@render localBranch(b, b.name, 0)}{/each}
    {#if branches.length || pinnedLocal.length}{@render branchNodes(branches, 0)}{:else}<div class="none">No branches yet</div>{/if}
  {/snippet}
  {#snippet newBranch()}
    <button class="head-action" title={repo.flow ? 'Git Flow' : 'Set Up Git Flow'} disabled={repo.busy || repo.info.head.unborn} onclick={(e) => menuAt(e, (at) => linked.flowMenu(repo, at))}
      ><Workflow size={14} strokeWidth={1.7} /></button
    >
    <button class="head-action" title="New Branch" disabled={repo.busy || repo.info.head.unborn} onclick={() => actions.newBranch(repo)}
      ><CirclePlus size={14} strokeWidth={1.7} /></button
    >
  {/snippet}
  {@render section('branches', 'Branches', repo.refs?.branches.length ?? 0, branchBody, newBranch)}

  {#snippet remotesBody()}
    {#each remotes as r (r.name)}
      {@const key = `remote:${r.name}`}
      <button
        class="item remote"
        style:padding-left="10px"
        title={r.url ?? r.name}
        aria-expanded={folderOpen(key)}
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
        {#each r.pinned as b (b.fullName)}{@render remoteBranch(b, b.name, 1)}{/each}
        {#if r.tree.length || r.pinned.length}{@render remoteNodes(r.name, r.tree, 1)}{:else}<div class="none nested">No branches — fetch or push one</div>{/if}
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
      {#each tags as t (t.name)}{@render item(0, Tag, t.name, t.oid, { menu: (at) => actions.tagMenu(repo, t.name, t.oid, at) })}{/each}
    {/snippet}
    {@render section('tags', 'Tags', tags.length, tagBody)}
  {/if}

  {#if stashes.length}
    {#snippet stashBody()}
      {#each stashes as s (s.oid)}{@render item(0, Archive, `Stash @{${s.index}}: ${s.message}`, s.oid, {
        title: `stash@{${s.index}}: ${s.message}`,
        onclick: () => void repo.showCommit(s.oid),
        menu: (at) => stashMenu(s, at),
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
        menu: (at) => linked.submoduleMenu(repo, s, at),
      })}
    {:else}
      {@render item(0, CirclePlus, 'Add Submodule…', null, { onclick: () => void linked.addSubmodule(repo) })}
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
        menu: (at) => linked.worktreeMenu(repo, w, at),
      })}
    {:else}
      {@render item(0, CirclePlus, 'Add Worktree…', null, { onclick: () => void linked.addWorktree(repo) })}
    {/each}
  {/snippet}
  {#snippet wtActions()}
    <button class="head-action" title="Add Worktree" disabled={repo.busy || repo.info.head.unborn} onclick={() => linked.addWorktree(repo)}><CirclePlus size={14} strokeWidth={1.7} /></button>
  {/snippet}
  {@render section('worktrees', 'Worktrees', worktrees.length, wtBody, wtActions)}

  {#if lfsPatterns.length || lfsLocks.length}
    {#snippet lfsBody()}
      {#each lfsPatterns as p (p)}
        {@render item(0, HardDrive, p, null, { title: `${p}: stored with Git LFS`, onclick: () => {}, menu: (at) => linked.lfsPatternMenu(repo, p, at) })}
      {/each}
      {#each lfsLocks as l (l.id)}
        {@render item(0, Lock, l.path, null, {
          hint: l.mine ? 'you' : l.owner,
          title: `${l.path}: locked by ${l.mine ? 'you' : l.owner || 'someone'}${l.lockedAt ? `, ${relativeTime(l.lockedAt)}` : ''}`,
          onclick: () => {},
          menu: (at) => linked.lfsLockMenu(repo, l, at),
        })}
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
  .views {
    margin-bottom: 8px;
  }
  .item.view {
    height: 30px;
    gap: 9px;
    padding-left: 10px;
  }
  .item.view.selected {
    font-weight: 600;
  }
  .item.view.selected :global(svg) {
    color: var(--accent);
  }
  .section {
    margin-top: 8px;
  }
  .section-head {
    display: flex;
    align-items: center;
  }
  .section-toggle {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 6px;
    height: 28px;
    padding: 0 8px 0 10px;
    font: inherit;
    font-size: 12px;
    font-weight: 600;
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
    display: flex;
  }
  /* An open section's arrow and buttons wait for the pointer or the keyboard. */
  .section-toggle .chev.open,
  .extra {
    opacity: 0;
  }
  /* The buttons take the count's place. */
  .section-head {
    position: relative;
  }
  .extra {
    position: absolute;
    /* The icon ends where the items' counts and check marks do. */
    right: 5px;
    display: flex;
    background: var(--bg-sidebar);
  }
  .section-head.has-extra:hover .count,
  .section-head.has-extra:focus-within .count {
    visibility: hidden;
  }
  .section-head:hover .chev.open,
  .section-head:hover .extra,
  .section-head:focus-within .chev.open,
  .section-head:focus-within .extra {
    opacity: 1;
  }
  .count {
    margin-left: auto;
    font-weight: 400;
    font-variant-numeric: tabular-nums;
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
    height: 28px;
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
  .row {
    position: relative;
    border-radius: 6px;
  }
  .row.dragged {
    opacity: 0.5;
  }
  .row.drop {
    box-shadow: inset 0 0 0 1.5px var(--accent);
    background: color-mix(in srgb, var(--accent) 12%, transparent);
  }
  .dragging,
  .dragging :global(*) {
    cursor: grabbing !important;
  }
  .dragging .row:hover .more {
    display: none;
  }
  .drag-label {
    position: fixed;
    z-index: 100;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 3px 8px;
    font-size: 12px;
    color: var(--fg);
    background: var(--bg-elevated);
    border: 1px solid var(--border);
    border-radius: 6px;
    box-shadow: 0 4px 12px rgb(0 0 0 / 0.18);
    pointer-events: none;
    white-space: nowrap;
  }
  .row.dim .label,
  .row.dim .item :global(svg) {
    opacity: 0.5;
  }
  /* Centered on the row with margins, not a half-pixel transform. */
  .more {
    position: absolute;
    inset-block: 0;
    right: 4px;
    display: none;
    align-items: center;
    justify-content: center;
    width: 22px;
    height: 22px;
    margin-block: auto;
    padding: 0;
    color: var(--fg-muted);
    background: var(--bg-hover);
    border: none;
    border-radius: 5px;
  }
  .more:hover {
    color: var(--fg);
    background: var(--bg-active);
  }
  /* The ⋯ button takes the place of the counts and check mark while hovered. */
  .row:hover .more {
    display: flex;
  }
  .pr {
    flex: none;
    display: flex;
    align-items: center;
    gap: 3px;
    font-size: 11.5px;
    color: var(--fg-muted);
    font-variant-numeric: tabular-nums;
  }
  .row:hover .pr,
  .row:hover .hint,
  .row:hover .item :global(.check) {
    visibility: hidden;
  }
  .item.selected {
    background: var(--bg-active);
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
    font-weight: 600;
  }
  .hint {
    flex: none;
    font-size: 11.5px;
    color: var(--fg-muted);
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
