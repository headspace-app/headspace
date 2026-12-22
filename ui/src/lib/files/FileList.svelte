<script lang="ts" generics="T">
  // Files as a folder tree or a flat list, with an optional status badge per file.
  import { ChevronDown, ChevronRight, File, Folder } from '@lucide/svelte';
  import { SvelteSet } from 'svelte/reactivity';
  import type { Snippet } from 'svelte';
  import { baseName, dirName } from '../format';
  import { buildTree, folderPaths, type TreeNode } from '../tree';

  interface Props {
    items: T[];
    pathOf: (item: T) => string;
    selected: string | null;
    onselect: (item: T) => void;
    mode: 'tree' | 'list';
    /** Drawn before the file icon (status badges). */
    badge?: Snippet<[T]>;
    /** Folders start collapsed (large trees). */
    collapsed?: boolean;
    /** Double-click, Enter or Space on a file. */
    onactivate?: (item: T) => void;
    /** Right-click on a file (it is selected first). */
    oncontext?: (item: T) => void;
    /** A press on a file or folder that may become a drag: the files it would carry. */
    ondrag?: (items: T[], e: PointerEvent) => void;
  }
  let { items, pathOf, selected, onselect, mode, badge, collapsed = false, onactivate, oncontext, ondrag }: Props = $props();

  /** Every file in a folder, open or not. */
  function leaves(nodes: TreeNode<T>[]): T[] {
    return nodes.flatMap((n) => (n.kind === 'leaf' ? [n.item] : leaves(n.children)));
  }

  const tree = $derived(buildTree(items, pathOf));
  // Remember folders the user closed (or opened, when starting collapsed).
  const toggled = new SvelteSet<string>();
  const isOpen = (path: string) => toggled.has(path) === collapsed;

  function toggle(path: string) {
    if (toggled.has(path)) toggled.delete(path);
    else toggled.add(path);
  }

  /** Visible rows in order, for keyboard navigation. */
  const rows = $derived.by(() => {
    if (mode === 'list') return items.map((item) => ({ item, path: pathOf(item) }));
    const out: { item: T; path: string }[] = [];
    const walk = (nodes: TreeNode<T>[]) => {
      for (const n of nodes) {
        if (n.kind === 'leaf') out.push({ item: n.item, path: n.path });
        else if (isOpen(n.path)) walk(n.children);
      }
    };
    walk(tree);
    return out;
  });

  function keydown(e: KeyboardEvent) {
    if ((e.key === 'Enter' || e.key === ' ') && onactivate) {
      const item = rows.find((r) => r.path === selected)?.item;
      if (item !== undefined) {
        e.preventDefault();
        onactivate(item);
      }
      return;
    }
    if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return;
    e.preventDefault();
    const i = rows.findIndex((r) => r.path === selected);
    const next = rows[Math.max(0, Math.min(rows.length - 1, i + (e.key === 'ArrowDown' ? 1 : -1)))];
    if (next) {
      onselect(next.item);
      // Read now: an event's currentTarget is gone once it has been handled.
      const host = e.currentTarget as HTMLElement | null;
      requestAnimationFrame(() => host?.querySelector('.file.selected')?.scrollIntoView({ block: 'nearest' }));
    }
  }

  export function expandAll() {
    toggled.clear();
    if (collapsed) for (const p of folderPaths(tree)) toggled.add(p);
  }
</script>

{#snippet fileRow(item: T, path: string, depth: number, label: string, hint: string)}
  <div
    class="file"
    class:selected={path === selected}
    style:padding-left="{8 + depth * 16}px"
    role="option"
    tabindex="-1"
    aria-selected={path === selected}
    onmousedown={() => onselect(item)}
    onpointerdown={(e) => ondrag?.([item], e)}
    ondblclick={() => onactivate?.(item)}
    oncontextmenu={(e) => {
      if (!oncontext) return;
      e.preventDefault();
      onselect(item);
      oncontext(item);
    }}
    title={path}
  >
    {#if badge}{@render badge(item)}{/if}
    <File size={14} strokeWidth={1.6} />
    <span class="name">{label}</span>
    {#if hint}<span class="hint">{hint}</span>{/if}
  </div>
{/snippet}

{#snippet nodes(list: TreeNode<T>[], depth: number)}
  <!-- A deleted file and a new folder can share a path: the kind keeps the keys apart. -->
  {#each list as n (`${n.kind}:${n.path}`)}
    {#if n.kind === 'folder'}
      <div class="folder" style:padding-left="{4 + depth * 16}px" role="treeitem" tabindex="-1" aria-selected="false" aria-expanded={isOpen(n.path)}
        onmousedown={() => !ondrag && toggle(n.path)}
        onclick={() => ondrag && toggle(n.path)}
        onpointerdown={(e) => ondrag?.(leaves(n.children), e)}
        onkeydown={() => {}}>
        {#if isOpen(n.path)}<ChevronDown size={12} />{:else}<ChevronRight size={12} />{/if}
        <Folder size={14} strokeWidth={1.6} class="folder-icon" />
        <span class="name">{n.name}</span>
      </div>
      {#if isOpen(n.path)}{@render nodes(n.children, depth + 1)}{/if}
    {:else}
      {@render fileRow(n.item, n.path, depth + 1, n.name, '')}
    {/if}
  {/each}
{/snippet}

<div class="files" role="listbox" tabindex="0" onkeydown={keydown}>
  {#if mode === 'tree'}
    {@render nodes(tree, 0)}
  {:else}
    {#each items as item (pathOf(item))}
      {@render fileRow(item, pathOf(item), 0, baseName(pathOf(item)), dirName(pathOf(item)))}
    {/each}
  {/if}
</div>

<style>
  .files {
    outline: none;
    padding: 4px 0;
  }
  .file,
  .folder {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 24px;
    padding-right: 8px;
    white-space: nowrap;
  }
  .file:hover,
  .folder:hover {
    background: var(--bg-hover);
  }
  .file.selected {
    background: var(--selection-inactive);
  }
  .files:focus-within .file.selected {
    color: var(--selection-fg);
    background: var(--selection);
  }
  .name {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .hint {
    overflow: hidden;
    text-overflow: ellipsis;
    color: var(--fg-muted);
    font-size: 12px;
  }
  .files:focus-within .file.selected .hint {
    color: inherit;
    opacity: 0.8;
  }
  .folder :global(.folder-icon) {
    color: var(--status-renamed);
  }
</style>
