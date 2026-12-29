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
    /** Drawn at the end of a file's row (line counts). */
    trail?: Snippet<[T]>;
    /** Folders start collapsed (large trees). */
    collapsed?: boolean;
    /** Double-click, Enter or Space on a file. */
    onactivate?: (item: T) => void;
    /** Right-click on a file (it is selected first). */
    oncontext?: (item: T) => void;
    /** A press on a file or folder that may become a drag: the files it would carry. */
    ondrag?: (items: T[], e: PointerEvent) => void;
  }
  let { items, pathOf, selected, onselect, mode, badge, trail, collapsed = false, onactivate, oncontext, ondrag }: Props = $props();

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

  type Row =
    | { kind: 'folder'; node: TreeNode<T> & { kind: 'folder' }; depth: number }
    | { kind: 'file'; item: T; path: string; depth: number; label: string; hint: string };

  /** Every row shown (open folders' contents), in order. */
  const shown = $derived.by((): Row[] => {
    if (mode === 'list')
      return items.map((item) => {
        const path = pathOf(item);
        return { kind: 'file', item, path, depth: 0, label: baseName(path), hint: dirName(path) };
      });
    const out: Row[] = [];
    const walk = (nodes: TreeNode<T>[], depth: number) => {
      for (const n of nodes) {
        if (n.kind === 'leaf') out.push({ kind: 'file', item: n.item, path: n.path, depth: depth + 1, label: n.name, hint: '' });
        else {
          out.push({ kind: 'folder', node: n, depth });
          if (isOpen(n.path)) walk(n.children, depth + 1);
        }
      }
    };
    walk(tree, 0);
    return out;
  });

  /** File rows in order, for keyboard navigation. */
  const rows = $derived(shown.flatMap((r) => (r.kind === 'file' ? [r] : [])));

  // Only the rows in view (and some around) are drawn: a checkout of a big project can
  // list tens of thousands of files. The list scrolls with whatever scrolls around it.
  const ROW = 28;
  const OVERSCAN = 30;
  let host = $state<HTMLDivElement>();
  let scroller = $state<HTMLElement | null>(null);
  let viewTop = $state(0);
  let viewHeight = $state(800);

  function measure() {
    if (!host || !scroller) return;
    const offset = host.getBoundingClientRect().top - scroller.getBoundingClientRect().top;
    viewTop = -offset;
    viewHeight = scroller.clientHeight;
  }

  $effect(() => {
    if (!host) return;
    let el = host.parentElement;
    while (el && !/(auto|scroll)/.test(getComputedStyle(el).overflowY)) el = el.parentElement;
    scroller = el;
    if (!el) return;
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(el);
    observer.observe(host);
    el.addEventListener('scroll', measure, { passive: true });
    return () => {
      observer.disconnect();
      el.removeEventListener('scroll', measure);
    };
  });

  // Rows above may have changed size (a commit message, the other list): measure again.
  $effect(() => {
    void shown.length;
    measure();
  });

  const first = $derived(scroller ? Math.max(0, Math.floor((viewTop - 4) / ROW) - OVERSCAN) : 0);
  const last = $derived(scroller ? Math.min(shown.length, Math.ceil((viewTop + viewHeight) / ROW) + OVERSCAN) : shown.length);
  const windowed = $derived(shown.slice(first, Math.max(first, last)));

  /** Scroll so row `i` of `shown` is in view. */
  function reveal(i: number) {
    if (!scroller || !host || i < 0) return;
    measure();
    const top = 4 + i * ROW;
    if (top < viewTop) scroller.scrollTop -= viewTop - top;
    else if (top + ROW > viewTop + viewHeight) scroller.scrollTop += top + ROW - (viewTop + viewHeight);
  }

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
      reveal(shown.indexOf(next));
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
    {#if !badge}<File size={14} strokeWidth={1.6} />{/if}
    <span class="name">{label}</span>
    {#if hint}<span class="hint">{hint}</span>{/if}
    {#if trail}<span class="trail">{@render trail(item)}</span>{/if}
  </div>
{/snippet}

<div class="files" role="listbox" tabindex="0" onkeydown={keydown} bind:this={host} style:height="{8 + shown.length * ROW}px">
  <div style:height="{first * ROW}px"></div>
  <!-- A deleted file and a new folder can share a path: the kind keeps the keys apart. -->
  {#each windowed as r (r.kind === 'folder' ? `folder:${r.node.path}` : `leaf:${r.path}`)}
    {#if r.kind === 'folder'}
      {@const n = r.node}
      <div class="folder" style:padding-left="{4 + r.depth * 16}px" role="treeitem" tabindex="0" aria-selected="false" aria-expanded={isOpen(n.path)}
        onmousedown={() => !ondrag && toggle(n.path)}
        onclick={() => ondrag && toggle(n.path)}
        onpointerdown={(e) => ondrag?.(leaves(n.children), e)}
        onkeydown={(e) => {
          // Enter or Space toggles; Right opens, Left closes.
          const want = e.key === 'ArrowRight' ? true : e.key === 'ArrowLeft' ? false : e.key === 'Enter' || e.key === ' ' ? !isOpen(n.path) : null;
          if (want === null) return;
          e.preventDefault();
          e.stopPropagation();
          if (want !== isOpen(n.path)) toggle(n.path);
        }}>
        {#if isOpen(n.path)}<ChevronDown size={12} />{:else}<ChevronRight size={12} />{/if}
        <Folder size={14} strokeWidth={1.6} class="folder-icon" />
        <span class="name">{n.name}</span>
      </div>
    {:else}
      {@render fileRow(r.item, r.path, r.depth, r.label, r.hint)}
    {/if}
  {/each}
</div>

<style>
  .files {
    outline: none;
    padding: 4px 0;
    box-sizing: border-box;
  }
  .file,
  .folder {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 28px;
    margin: 0 8px;
    padding-right: 8px;
    white-space: nowrap;
    border-radius: 7px;
    box-sizing: border-box;
  }
  .file:hover,
  .folder:hover {
    background: var(--bg-hover);
  }
  .file.selected {
    background: var(--bg-active);
  }
  .files:focus-within .file.selected {
    background: var(--row-selected);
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
  /* The name keeps its room before the folder does. */
  .file .name {
    flex: 0 1 auto;
  }
  .file .hint {
    flex: 0 9999 auto;
  }
  .trail {
    flex: none;
    margin-left: auto;
    font-size: 12px;
    font-variant-numeric: tabular-nums;
  }
  .folder :global(svg) {
    flex: none;
    color: var(--fg-muted);
  }
</style>
