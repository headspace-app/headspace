<script lang="ts">
  // The commit list: a virtual list (only visible rows exist in the DOM) whose rows come
  // from Rust in pages. A row is one line across a wide list (graph, ref badges and subject,
  // then author, short SHA and age in aligned columns), or two in a narrow one beside the
  // details (`twoLines`): the subject, then author, age and ref badges.
  import { onMount } from 'svelte';
  import { relativeTime, shortDate, shortSha } from '../format';
  import { commitMenu, commitsMenu } from '../repo/actions';
  import { isMac } from '../platform';
  import type { RepoTab } from '../repo/repo.svelte';
  import Avatar from '../ui/Avatar.svelte';
  import RefPill from '../ui/RefPill.svelte';
  import GraphCell, { LANE } from './GraphCell.svelte';

  const OVERSCAN = 10;

  let { repo, twoLines = false }: { repo: RepoTab; twoLines?: boolean } = $props();
  const ROW = $derived(twoLines ? 56 : 32);

  let el: HTMLDivElement;
  let scrollTop = $state(0);
  let viewHeight = $state(0);
  let viewWidth = $state(0);

  /** Filtering by the toolbar search: the matching rows only (without the graph, which
   *  needs them all). */
  const filtered = $derived(repo.matches);
  const total = $derived(filtered ? filtered.length : repo.count);
  /** History row shown at display position `i`. */
  const rowAt = (i: number) => (filtered ? filtered[i] : i);
  /** Display position of history row `index` (-1 when filtered out). */
  const positionOf = (index: number) => (filtered ? filtered.indexOf(index) : index);

  // Browsers stop at a page height of some millions of pixels (about 1.2M rows). Past
  // that the scroll area is shorter than the list, and a pixel of scrolling moves further:
  // `top` is where the view starts in the full list.
  const MAX_HEIGHT = 8_000_000;
  const fullHeight = $derived(total * ROW);
  const height = $derived(Math.min(fullHeight, MAX_HEIGHT));
  const ratio = $derived(height > viewHeight ? Math.max(1, (fullHeight - viewHeight) / (height - viewHeight)) : 1);
  const top = $derived(scrollTop * ratio);
  /** Scroll so the view starts at `y` in the full list. */
  const scrollToY = (y: number) => (el.scrollTop = y / ratio);

  const first = $derived(Math.max(0, Math.floor(top / ROW) - OVERSCAN));
  const last = $derived(Math.min(total, Math.ceil((top + viewHeight) / ROW) + OVERSCAN));
  const visible = $derived(Array.from({ length: Math.max(0, last - first) }, (_, i) => first + i));
  /** A wide graph leaves the subjects most of a narrow list. */
  const maxLanes = $derived(twoLines ? Math.max(4, Math.floor((viewWidth * 0.3) / LANE)) : 24);
  const graphWidth = $derived(filtered ? 8 : Math.min(repo.maxWidth, maxLanes) * LANE + 8);

  function reveal(index: number, center: boolean) {
    if (!el) return;
    const position = positionOf(index);
    if (position < 0) return;
    const y = position * ROW;
    const now = el.scrollTop * ratio;
    if (center && (y < now || y + ROW > now + el.clientHeight)) {
      scrollToY(y - el.clientHeight / 2 + ROW / 2);
    } else if (y < now) {
      scrollToY(y);
    } else if (y + ROW > now + el.clientHeight) {
      scrollToY(y + ROW - el.clientHeight);
    }
  }

  // Branch clicks and parent links ask for the selection to be shown.
  $effect(() => {
    if (repo.revealRequest && repo.selectedIndex !== null) reveal(repo.selectedIndex, true);
  });

  // Shown again (another view, or the details moved): start at the selected commit.
  onMount(() => {
    if (repo.selectedIndex !== null) reveal(repo.selectedIndex, true);
  });

  function keydown(e: KeyboardEvent) {
    // Shift moves the far end of the selection; the selected commit stays the anchor.
    const from = e.shiftKey && repo.rangeEnd !== null ? repo.rangeEnd : repo.selectedIndex;
    const i = from === null ? -1 : positionOf(from);
    const page = Math.max(1, Math.floor(el.clientHeight / ROW) - 1);
    const target =
      e.key === 'ArrowDown' ? i + 1
      : e.key === 'ArrowUp' ? i - 1
      : e.key === 'PageDown' ? i + page
      : e.key === 'PageUp' ? i - page
      : e.key === 'Home' ? 0
      : e.key === 'End' ? total - 1
      : null;
    if (target === null || total === 0) return;
    e.preventDefault();
    const index = rowAt(Math.max(0, Math.min(total - 1, target)));
    if (e.shiftKey) {
      void repo.selectRange(index, filtered);
      reveal(index, false);
      return;
    }
    repo.multi.clear();
    void repo.select(index);
    reveal(index, false);
  }
</script>

<div
  class="list"
  role="listbox"
  tabindex="0"
  aria-label="Commits"
  bind:this={el}
  bind:clientHeight={viewHeight}
  bind:clientWidth={viewWidth}
  onscroll={(e) => (scrollTop = e.currentTarget.scrollTop)}
  onkeydown={keydown}
>
  {#if repo.historyLoaded && repo.count === 0}
    <div class="empty">No commits yet</div>
  {:else if filtered && filtered.length === 0}
    <div class="empty">No matching commits</div>
  {/if}
  <div class="spacer" style:height="{height}px">
    {#each visible as p (rowAt(p))}
      {@const i = rowAt(p)}
      {@const row = repo.row(i)}
      <div
        class="row"
        class:two={twoLines}
        class:selected={repo.multi.size ? repo.multi.has(i) : repo.selectedIndex === i}
        role="option"
        tabindex="-1"
        aria-selected={repo.multi.size ? repo.multi.has(i) : repo.selectedIndex === i}
        style:top="{p * ROW - top + scrollTop}px"
        onmousedown={(e) => {
          // Right-click on a selected commit keeps the selection for its menu.
          if (e.button === 2 && repo.multi.has(i)) return;
          if (e.button === 0 && (isMac ? e.metaKey : e.ctrlKey)) void repo.toggleSelect(i);
          else if (e.button === 0 && e.shiftKey) {
            e.preventDefault();
            void repo.selectRange(i, filtered);
          } else {
            repo.multi.clear();
            void repo.select(i);
          }
        }}
        oncontextmenu={(e) => {
          e.preventDefault();
          if (repo.multi.size > 1 && repo.multi.has(i)) commitsMenu(repo, repo.selectedRows);
          else if (row) commitMenu(repo, row);
        }}
      >
        {#if row}
          <div class="graph" style:width="{graphWidth}px">
            {#if !filtered}
              <GraphCell
                graph={row.graph}
                height={ROW}
                merge={row.parents.length > 1}
                current={row.oid === repo.info.head.oid}
              />
            {/if}
          </div>
          {#if twoLines}
            <div class="lines">
              <span class="subject" class:merge={row.parents.length > 1} title={row.summary}>{row.summary}</span>
              <span class="meta">
                <span class="by" title="{row.authorName} <{row.authorEmail}>, {shortDate(row.time)}">{row.authorName} · {relativeTime(row.time)}</span>
                {#if row.refs.length}<span class="refs">{#each row.refs as label (label.kind + label.name)}<RefPill {label} />{/each}</span>{/if}
              </span>
            </div>
          {:else}
            <div class="main">
              {#each row.refs as label (label.kind + label.name)}<RefPill {label} />{/each}
              <span class="subject" class:merge={row.parents.length > 1} title={row.summary}>{row.summary}</span>
            </div>
            <span class="author" title="{row.authorName} <{row.authorEmail}>"
              ><Avatar name={row.authorName} email={row.authorEmail} size={16} /><span class="author-name">{row.authorName}</span></span
            >
            <span class="sha">{shortSha(row.oid)}</span>
            <span class="date" title={shortDate(row.time)}>{relativeTime(row.time)}</span>
          {/if}
        {/if}
      </div>
    {/each}
  </div>
</div>

<style>
  .list {
    height: 100%;
    overflow: auto;
    container: commits / inline-size;
    outline: none;
    position: relative;
  }
  .spacer {
    position: relative;
    min-width: 100%;
  }
  .row {
    position: absolute;
    left: 0;
    right: 0;
    height: 32px;
    display: flex;
    align-items: center;
    gap: 12px;
    padding-right: 14px;
    white-space: nowrap;
    box-sizing: border-box;
  }
  .row:hover {
    background: var(--bg-hover);
  }
  .row.selected {
    background: var(--bg-active);
  }
  .list:focus-within .row.selected,
  .list:focus .row.selected {
    background: var(--row-selected);
  }
  .row.two {
    height: 56px;
    gap: 8px;
  }
  .lines {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .lines .subject {
    flex: none;
    font-weight: 500;
    line-height: 18px;
  }
  .meta {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 18px;
    font-size: 12px;
    color: var(--fg-muted);
  }
  .by {
    flex: 1 0 auto;
    max-width: 45%;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  /* Many labels: they shrink, then the last ones are cut (all are in the details). */
  .refs {
    flex: 0 1 auto;
    min-width: 0;
    margin-left: auto;
    display: flex;
    gap: 4px;
    overflow: hidden;
  }
  .refs > :global(.pill) {
    flex-shrink: 1;
    min-width: 36px;
  }
  .graph {
    flex: none;
    align-self: stretch;
    padding-left: 10px;
    overflow: hidden;
  }
  .main {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 5px;
    overflow: hidden;
  }
  /* Many labels on one commit: each shrinks before the subject disappears entirely. */
  .main > :global(.pill) {
    flex-shrink: 1;
    min-width: 40px;
  }
  .subject {
    flex: 1 1 auto;
    min-width: 60px;
    overflow: hidden;
    text-overflow: ellipsis;
    color: var(--fg);
  }
  .subject.merge {
    color: var(--fg-muted);
  }
  .selected .subject {
    font-weight: 500;
  }
  /* Fixed-width columns on the right so they line up from row to row. */
  .author {
    flex: none;
    width: 150px;
    display: flex;
    align-items: center;
    gap: 6px;
    overflow: hidden;
    font-size: 12px;
    color: var(--fg-muted);
  }
  .author-name {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .sha {
    flex: none;
    width: 58px;
    font-family: var(--font-mono);
    font-size: 11.5px;
    color: var(--fg-muted);
  }
  .date {
    flex: none;
    width: 76px;
    text-align: right;
    font-size: 12px;
    color: var(--fg-muted);
    font-variant-numeric: tabular-nums;
  }
  /* Narrow lists: drop the author column first. */
  @container commits (max-width: 560px) {
    .author {
      display: none;
    }
  }
  .empty {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--fg-muted);
  }
</style>
