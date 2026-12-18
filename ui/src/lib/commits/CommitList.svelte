<script lang="ts">
  // The commit list: a virtual list (only visible rows exist in the DOM) whose rows come
  // from Rust in pages. Each row: graph, then subject over author and refs, then SHA over age.
  import { relativeTime, shortDate, shortSha } from '../format';
  import type { RepoTab } from '../repo/repo.svelte';
  import Avatar from '../ui/Avatar.svelte';
  import RefPill from '../ui/RefPill.svelte';
  import GraphCell, { LANE } from './GraphCell.svelte';

  const ROW = 50;
  const OVERSCAN = 10;

  let { repo }: { repo: RepoTab } = $props();

  let el: HTMLDivElement;
  let scrollTop = $state(0);
  let viewHeight = $state(0);

  const first = $derived(Math.max(0, Math.floor(scrollTop / ROW) - OVERSCAN));
  const last = $derived(Math.min(repo.count, Math.ceil((scrollTop + viewHeight) / ROW) + OVERSCAN));
  const visible = $derived(Array.from({ length: Math.max(0, last - first) }, (_, i) => first + i));
  const graphWidth = $derived(Math.min(repo.maxWidth, 24) * LANE + 8);

  function reveal(index: number, center: boolean) {
    if (!el) return;
    const top = index * ROW;
    if (center && (top < el.scrollTop || top + ROW > el.scrollTop + el.clientHeight)) {
      el.scrollTop = top - el.clientHeight / 2 + ROW / 2;
    } else if (top < el.scrollTop) {
      el.scrollTop = top;
    } else if (top + ROW > el.scrollTop + el.clientHeight) {
      el.scrollTop = top + ROW - el.clientHeight;
    }
  }

  // Branch clicks and parent links ask for the selection to be shown.
  $effect(() => {
    if (repo.revealRequest && repo.selectedIndex !== null) reveal(repo.selectedIndex, true);
  });

  function keydown(e: KeyboardEvent) {
    const i = repo.selectedIndex ?? -1;
    const page = Math.max(1, Math.floor(el.clientHeight / ROW) - 1);
    const target =
      e.key === 'ArrowDown' ? i + 1
      : e.key === 'ArrowUp' ? i - 1
      : e.key === 'PageDown' ? i + page
      : e.key === 'PageUp' ? i - page
      : e.key === 'Home' ? 0
      : e.key === 'End' ? repo.count - 1
      : null;
    if (target === null) return;
    e.preventDefault();
    const clamped = Math.max(0, Math.min(repo.count - 1, target));
    void repo.select(clamped);
    reveal(clamped, false);
  }
</script>

<div
  class="list"
  role="listbox"
  tabindex="0"
  aria-label="Commits"
  bind:this={el}
  bind:clientHeight={viewHeight}
  onscroll={() => (scrollTop = el.scrollTop)}
  onkeydown={keydown}
>
  {#if repo.historyLoaded && repo.count === 0}
    <div class="empty">No commits yet</div>
  {/if}
  <div class="spacer" style:height="{repo.count * ROW}px">
    {#each visible as i (i)}
      {@const row = repo.row(i)}
      <div
        class="row"
        class:selected={repo.selectedIndex === i}
        role="option"
        tabindex="-1"
        aria-selected={repo.selectedIndex === i}
        style:top="{i * ROW}px"
        onmousedown={() => void repo.select(i)}
      >
        {#if row}
          <div class="graph" style:width="{graphWidth}px">
            <GraphCell
              graph={row.graph}
              height={ROW}
              merge={row.parents.length > 1}
              current={row.oid === repo.info.head.oid}
            />
          </div>
          <div class="main">
            <div class="subject" class:merge={row.parents.length > 1}>{row.summary}</div>
            <div class="meta">
              <span class="author"><Avatar name={row.authorName} email={row.authorEmail} size={16} /><span>{row.authorName}</span></span>
              {#each row.refs as label (label.kind + label.name)}<RefPill {label} />{/each}
            </div>
          </div>
          <div class="side">
            <span class="sha">{shortSha(row.oid)}</span>
            <span class="date" title={shortDate(row.time)}>{relativeTime(row.time)}</span>
          </div>
        {/if}
      </div>
    {/each}
  </div>
</div>

<style>
  .list {
    height: 100%;
    overflow: auto;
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
    height: 50px;
    display: flex;
    align-items: center;
    gap: 12px;
    padding-right: 14px;
    white-space: nowrap;
    border-bottom: 1px solid var(--border);
    box-sizing: border-box;
  }
  .row::before {
    content: '';
    position: absolute;
    left: 0;
    top: 0;
    bottom: 0;
    width: 3px;
  }
  .row:hover {
    background: var(--bg-hover);
  }
  .row.selected {
    background: var(--row-selected);
  }
  .row.selected::before {
    background: var(--fg-faint);
  }
  .list:focus-within .row.selected::before {
    background: var(--accent);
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
    flex-direction: column;
    gap: 4px;
  }
  .subject {
    overflow: hidden;
    text-overflow: ellipsis;
    font-size: 13.5px;
    color: var(--fg);
  }
  .subject.merge {
    color: var(--fg-muted);
  }
  .selected .subject {
    color: var(--fg);
    font-weight: 500;
  }
  .meta {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    overflow: hidden;
    font-size: 12px;
    color: var(--fg-muted);
  }
  .author {
    flex: none;
    display: flex;
    align-items: center;
    gap: 6px;
    max-width: 200px;
    margin-right: 2px;
    overflow: hidden;
  }
  .author span {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .side {
    flex: none;
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 4px;
  }
  .sha {
    padding: 1px 6px;
    font-family: var(--font-mono);
    font-size: 11.5px;
    color: var(--fg-muted);
    background: var(--bg-chip);
    border: 1px solid var(--border);
    border-radius: 4px;
  }
  .date {
    font-size: 12px;
    color: var(--fg-muted);
    font-variant-numeric: tabular-nums;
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
