<script lang="ts">
  // Repository Manager sidebar: Services (signed-in accounts), Repositories (the user's
  // list, in folders) and Recent. Click shows a repository's summary; double-click opens it.
  // Repositories and folders can be dragged onto folders (or the Repositories heading, for
  // the top level); a recent repository dragged there is added. Folders dropped from the
  // file manager are added (a folder of repositories is scanned). Each repository shows its
  // status: commits to push and pull, and changed files.
  import { ArrowDown, ArrowUp, ChevronDown, ChevronRight, CircleUserRound, Clock, Folder, GitBranch, Plus } from '@lucide/svelte';
  import { getCurrentWebview } from '@tauri-apps/api/webview';
  import { SvelteSet } from 'svelte/reactivity';
  import { accounts } from '../accounts/accounts.svelte';
  import { zoom } from '../theme';
  import { workspace } from '../workspace.svelte';
  import { addDropped, addMenu, baseName, folderMenu, repoMenu } from './actions';
  import { badges, badgeText } from './badges.svelte';
  import { addRepos, moveFolder, moveRepo, tree, type FolderNode } from './library';

  $effect(() => {
    if (!accounts.loaded) void accounts.refresh().catch(() => {});
  });

  const closed = new SvelteSet<number>();
  const sections = new SvelteSet<string>();
  const t = $derived(tree(workspace.library));

  // ---- Badges: when shown, when the list changes, and when the window comes back.
  const listed = $derived([...workspace.library.repos.map((r) => r.path), ...workspace.recent]);
  $effect(() => {
    void badges.load(listed, true);
  });
  $effect(() => {
    const again = () => void badges.load(listed);
    window.addEventListener('focus', again);
    return () => window.removeEventListener('focus', again);
  });

  function plusMenu(e: MouseEvent) {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    addMenu({ x: r.left, y: r.bottom + 4 });
  }

  const toggleFolder = (id: number) => (closed.has(id) ? closed.delete(id) : closed.add(id));
  const toggleSection = (name: string) => (sections.has(name) ? sections.delete(name) : sections.add(name));

  // ---- Dragging repositories and folders (pointer events: HTML drag and drop is taken
  // over by the window's file drop on Windows).
  type Item = { kind: 'repo'; path: string; inLibrary: boolean } | { kind: 'folder'; id: number };
  /** `over`: the folder id, 'top' for the top level, or null. */
  type Drag = { item: Item; label: string; x0: number; y0: number; x: number; y: number; moved: boolean; over: number | 'top' | null };
  let drag = $state<Drag | null>(null);
  let swallowClick = false;

  function dragStart(item: Item, label: string, e: PointerEvent) {
    if (e.button !== 0 || e.shiftKey || e.metaKey || e.ctrlKey || e.altKey) return;
    drag = { item, label, x0: e.clientX, y0: e.clientY, x: e.clientX, y: e.clientY, moved: false, over: null };
    window.addEventListener('pointermove', dragMove);
    window.addEventListener('pointerup', dragEnd, { once: true });
    window.addEventListener('keydown', dragKey);
  }

  /** Where the dragged item may go: not where it already is, nor a folder into itself. */
  function allowed(item: Item, to: number | 'top'): boolean {
    const folder = to === 'top' ? null : to;
    const lib = workspace.library;
    if (item.kind === 'repo') return !item.inLibrary || lib.repos.find((r) => r.path === item.path)?.folder !== folder;
    if (folder === item.id) return false;
    const f = lib.folders.find((x) => x.id === item.id);
    return !!f && f.parent !== folder && moveFolder(lib, item.id, folder) !== lib;
  }

  function dragMove(e: PointerEvent) {
    if (!drag) return;
    drag.x = e.clientX;
    drag.y = e.clientY;
    if (!drag.moved && Math.hypot(e.clientX - drag.x0, e.clientY - drag.y0) < 5) return;
    drag.moved = true;
    const zone = document.elementFromPoint(e.clientX, e.clientY)?.closest<HTMLElement>('[data-drop-folder]')?.dataset.dropFolder;
    const to = zone === undefined ? null : zone === 'top' ? 'top' : Number(zone);
    drag.over = to !== null && allowed(drag.item, to) ? to : null;
  }

  function dragStop() {
    window.removeEventListener('pointermove', dragMove);
    window.removeEventListener('pointerup', dragEnd);
    window.removeEventListener('keydown', dragKey);
    drag = null;
  }

  function dragEnd() {
    const d = drag;
    dragStop();
    if (!d?.moved) return;
    swallowClick = true;
    setTimeout(() => (swallowClick = false));
    if (d.over === null) return;
    const folder = d.over === 'top' ? null : d.over;
    const lib = workspace.library;
    if (d.item.kind === 'folder') workspace.setLibrary(moveFolder(lib, d.item.id, folder));
    else if (d.item.inLibrary) workspace.setLibrary(moveRepo(lib, d.item.path, folder));
    else workspace.setLibrary(addRepos(lib, [d.item.path], folder));
    if (folder !== null) closed.delete(folder);
  }

  function dragKey(e: KeyboardEvent) {
    if (e.key === 'Escape') dragStop();
  }

  $effect(() => dragStop);

  // ---- Folders dropped from the file manager onto the Repositories section.
  let filesOver = $state<number | 'top' | null>(null);
  let section = $state<HTMLElement>();

  function zoneAt(p: { x: number; y: number }): number | 'top' | null {
    // Physical pixels → page coordinates (the text size setting zooms the page).
    const x = p.x / window.devicePixelRatio / zoom;
    const y = p.y / window.devicePixelRatio / zoom;
    const el = document.elementFromPoint(x, y);
    if (!el || !section?.contains(el)) return null;
    const z = el.closest<HTMLElement>('[data-drop-folder]')?.dataset.dropFolder;
    return z === undefined || z === 'top' ? 'top' : Number(z);
  }

  $effect(() => {
    let stop: (() => void) | undefined;
    let gone = false;
    void getCurrentWebview()
      .onDragDropEvent((e) => {
        const p = e.payload;
        if (p.type === 'over' || p.type === 'enter') filesOver = zoneAt(p.position);
        else if (p.type === 'leave') filesOver = null;
        else if (p.type === 'drop') {
          const to = zoneAt(p.position);
          filesOver = null;
          if (to !== null && p.paths.length) void addDropped(p.paths, to === 'top' ? null : to);
        }
      })
      .then((u) => (gone ? u() : (stop = u)));
    return () => {
      gone = true;
      stop?.();
    };
  });
</script>

{#snippet repoRow(path: string, depth: number, inLibrary: boolean)}
  {@const b = badges.map.get(path)}
  <button
    class="row"
    class:on={workspace.selected === path}
    class:missing={b?.missing}
    class:dragging={drag?.moved && drag.item.kind === 'repo' && drag.item.path === path}
    style:padding-left="{12 + depth * 14}px"
    title={b ? `${path}\n${badgeText(b)}` : path}
    onpointerdown={(e) => dragStart({ kind: 'repo', path, inLibrary }, baseName(path), e)}
    onclick={() => !swallowClick && (workspace.selected = path)}
    ondblclick={() => void workspace.openRepository(path)}
    oncontextmenu={(e) => {
      e.preventDefault();
      repoMenu(path, inLibrary);
    }}
  >
    {#if inLibrary}<GitBranch size={14} strokeWidth={1.6} />{:else}<Clock size={14} strokeWidth={1.6} />{/if}
    <span class="name">{baseName(path)}</span>
    {#if b && !b.missing}
      <span class="badges">
        {#if b.busy}<span class="busy">!</span>{/if}
        {#if b.ahead}<span class="sync"><ArrowUp size={10} strokeWidth={2.2} />{b.ahead}</span>{/if}
        {#if b.behind}<span class="sync"><ArrowDown size={10} strokeWidth={2.2} />{b.behind}</span>{/if}
        {#if b.changes}<span class="changes">{b.changes}</span>{/if}
      </span>
    {/if}
  </button>
{/snippet}

{#snippet folderRows(node: FolderNode, depth: number)}
  {@const open = !closed.has(node.folder.id)}
  <button
    class="row folder"
    class:drop={drag?.over === node.folder.id || filesOver === node.folder.id}
    class:dragging={drag?.moved && drag.item.kind === 'folder' && drag.item.id === node.folder.id}
    data-drop-folder={node.folder.id}
    style:padding-left="{4 + depth * 14}px"
    aria-expanded={open}
    onpointerdown={(e) => dragStart({ kind: 'folder', id: node.folder.id }, node.folder.name, e)}
    onclick={() => !swallowClick && toggleFolder(node.folder.id)}
    oncontextmenu={(e) => {
      e.preventDefault();
      folderMenu(node.folder.id);
    }}
  >
    {#if open}<ChevronDown size={12} />{:else}<ChevronRight size={12} />{/if}
    <Folder size={14} strokeWidth={1.6} />
    <span class="name">{node.folder.name}</span>
    <span class="count">{node.repos.length || ''}</span>
  </button>
  {#if open}
    {#each node.folders as child (child.folder.id)}{@render folderRows(child, depth + 1)}{/each}
    {#each node.repos as r (r.path)}{@render repoRow(r.path, depth + 1, true)}{/each}
  {/if}
{/snippet}

<section>
  <h3>
    <button class="head" onclick={() => toggleSection('services')} aria-expanded={!sections.has('services')}>
      {#if sections.has('services')}<ChevronRight size={12} />{:else}<ChevronDown size={12} />{/if} Services
    </button>
  </h3>
  {#if !sections.has('services')}
    {#each accounts.list as a (a.id)}
      <div class="row static" title="{a.login} on {a.host}"><CircleUserRound size={14} strokeWidth={1.6} /> <span class="name">{a.login}</span><span class="host">{a.host}</span></div>
    {/each}
    <button class="row action" onclick={() => (accounts.signIn = {})}><Plus size={14} strokeWidth={1.6} /> {accounts.list.length ? 'Add Account…' : 'Sign In…'}</button>
  {/if}
</section>

<section bind:this={section} class="repos" class:files-over={filesOver !== null}>
  <h3 data-drop-folder="top" class:drop={drag?.over === 'top' || filesOver === 'top'}>
    <button class="head" onclick={() => toggleSection('repos')} aria-expanded={!sections.has('repos')}>
      {#if sections.has('repos')}<ChevronRight size={12} />{:else}<ChevronDown size={12} />{/if} Repositories
    </button>
    <button class="add" title="Add Repositories" aria-label="Add Repositories" onclick={plusMenu}><Plus size={13} /></button>
  </h3>
  {#if !sections.has('repos')}
    {#each t.folders as node (node.folder.id)}{@render folderRows(node, 0)}{/each}
    {#each t.repos as r (r.path)}{@render repoRow(r.path, 0, true)}{/each}
    {#if !t.folders.length && !t.repos.length}
      <div class="empty" data-drop-folder="top">Add repositories with <b>+</b>, scan a folder for them, or drop folders here.</div>
    {/if}
  {/if}
</section>

<section>
  <h3>
    <button class="head" onclick={() => toggleSection('recent')} aria-expanded={!sections.has('recent')}>
      {#if sections.has('recent')}<ChevronRight size={12} />{:else}<ChevronDown size={12} />{/if} Recent
    </button>
  </h3>
  {#if !sections.has('recent')}
    {#each workspace.recent as path (path)}{@render repoRow(path, 0, false)}{:else}<div class="empty">No recent repositories</div>{/each}
  {/if}
</section>

{#if drag?.moved}
  <div class="drag-label" style:left="{drag.x + 12}px" style:top="{drag.y + 8}px">
    {drag.label}{#if drag.over !== null}<span class="to">
        → {drag.over === 'top' ? 'Top Level' : (workspace.library.folders.find((f) => f.id === drag!.over)?.name ?? '')}</span
      >{/if}
  </div>
{/if}

<style>
  section {
    margin-bottom: 8px;
  }
  h3 {
    display: flex;
    align-items: center;
    margin: 0;
    height: var(--row-height);
  }
  .head {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 4px;
    height: 100%;
    padding: 0;
    font: inherit;
    font-size: 13px;
    font-weight: 600;
    color: var(--fg-muted);
    text-align: left;
    background: none;
    border: none;
  }
  .add {
    display: flex;
    padding: 3px;
    color: var(--fg-muted);
    background: none;
    border: none;
    border-radius: 4px;
  }
  .add:hover {
    color: var(--fg);
    background: var(--bg-hover);
  }
  .row {
    display: flex;
    align-items: center;
    gap: 7px;
    width: 100%;
    height: var(--row-height);
    padding: 0 8px 0 12px;
    /* Account rows are divs: keep their padding inside the width, as buttons do. */
    box-sizing: border-box;
    font: inherit;
    color: var(--fg);
    text-align: left;
    background: none;
    border: none;
    border-radius: 6px;
  }
  .row:not(.static):hover {
    background: var(--bg-hover);
  }
  .row.on {
    color: var(--selection-fg);
    background: var(--selection);
  }
  .row.on:hover {
    background: var(--selection);
  }
  .folder {
    gap: 5px;
  }
  .drop,
  .row.drop:hover {
    background: var(--selection-subtle, var(--bg-active));
    box-shadow: inset 0 0 0 1px var(--accent);
    border-radius: 6px;
  }
  .files-over {
    border-radius: 8px;
    box-shadow: inset 0 0 0 1px var(--border);
  }
  .dragging {
    opacity: 0.5;
  }
  .missing .name {
    color: var(--fg-faint);
    text-decoration: line-through;
  }
  .badges {
    display: flex;
    align-items: center;
    gap: 5px;
    margin-left: auto;
    font-size: 11px;
    font-variant-numeric: tabular-nums;
    color: var(--fg-muted);
  }
  .sync {
    display: inline-flex;
    align-items: center;
  }
  .changes {
    min-width: 16px;
    padding: 0 4px;
    line-height: 15px;
    text-align: center;
    color: var(--fg);
    background: var(--bg-chip);
    border: 1px solid var(--border);
    border-radius: 8px;
  }
  .busy {
    font-weight: 700;
    color: var(--warning, var(--danger));
  }
  .row.on .badges,
  .row.on .changes {
    color: inherit;
  }
  .drag-label {
    position: fixed;
    z-index: 100;
    padding: 3px 8px;
    font-size: 12px;
    color: var(--fg);
    pointer-events: none;
    background: var(--bg-elevated);
    border: 1px solid var(--border);
    border-radius: 6px;
    box-shadow: 0 4px 14px rgba(0, 0, 0, 0.18);
  }
  .drag-label .to {
    color: var(--fg-muted);
  }
  .name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .count,
  .host {
    margin-left: auto;
    font-size: 11.5px;
    color: var(--fg-faint);
  }
  /* The login keeps its room; a long server name shortens first. */
  .static .name {
    flex: none;
    max-width: 60%;
  }
  .host {
    min-width: 0;
    padding-left: 8px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .action {
    color: var(--fg-muted);
  }
  .action:hover {
    color: var(--fg);
  }
  .empty {
    padding: 2px 12px 4px 20px;
    font-size: 12px;
    color: var(--fg-muted);
  }
</style>
