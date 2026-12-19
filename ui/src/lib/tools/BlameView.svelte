<script lang="ts">
  // Blame: every line of a file with the commit that last changed it. Lines from the same
  // commit in a row share one label; a bar shows how old the commit is in this file.
  // Clicking a label highlights all its lines; the menu shows it in the main window or
  // blames the file as it was before it.
  import { FileClock } from '@lucide/svelte';
  import { writeText } from '../clipboard';
  import { relativeTime, shortDate, shortSha } from '../format';
  import * as ipc from '../ipc';
  import type { Blame } from '../ipc';
  import { popup } from '../ui/menu';
  import { ages, runStarts, UNCOMMITTED } from './blame';
  import { openTool, selectInMain } from './windows';

  const ROW = 20;
  const OVERSCAN = 20;

  let { repoId, path, rev }: { repoId: number; path: string; rev: string | null } = $props();

  let blame = $state<Blame | null>(null);
  let error = $state<string | null>(null);
  let picked = $state<number | null>(null);
  let scrollTop = $state(0);
  let viewHeight = $state(0);

  $effect(() => {
    let stale = false;
    blame = null;
    error = null;
    ipc
      .repoBlame(repoId, path, rev)
      .then((b) => !stale && (blame = b))
      .catch((e) => !stale && (error = String(e)));
    return () => (stale = true);
  });

  const starts = $derived(blame ? runStarts(blame) : []);
  const age = $derived(blame ? ages(blame) : []);
  const count = $derived(blame?.lines.length ?? 0);
  const first = $derived(Math.max(0, Math.floor(scrollTop / ROW) - OVERSCAN));
  const last = $derived(Math.min(count, Math.ceil((scrollTop + viewHeight) / ROW) + OVERSCAN));
  const digits = $derived(String(count).length);

  function menu(e: MouseEvent, index: number) {
    e.preventDefault();
    const c = blame!.commits[index];
    if (UNCOMMITTED.test(c.oid)) return;
    void popup([
      { label: 'Show in Commits', action: () => selectInMain(repoId, c.oid) },
      { label: 'Blame Before This Commit', action: () => void openTool({ tool: 'blame', repoId, path: c.path, rev: `${c.oid}^` }) },
      'separator',
      { label: 'Copy SHA', action: () => void writeText(c.oid) },
      { label: 'Copy Subject', action: () => void writeText(c.summary) },
    ]);
  }
</script>

<header class="bar">
  <FileClock size={15} />
  <span class="path">{path}</span>
  <span class="at">{rev === null ? 'Working copy' : rev.endsWith('^') ? `Before ${shortSha(rev.slice(0, -1))}` : `At ${shortSha(rev)}`}</span>
  {#if blame}<span class="count">{blame.commits.length} {blame.commits.length === 1 ? 'commit' : 'commits'}</span>{/if}
</header>

{#if error}
  <p class="error">{error}</p>
{:else if !blame}
  <p class="loading">Reading history…</p>
{:else}
  <div class="lines" bind:clientHeight={viewHeight} onscroll={(e) => (scrollTop = e.currentTarget.scrollTop)}>
    <div class="spacer" style:height="{count * ROW}px">
      {#each { length: last - first } as _, k (first + k)}
        {@const i = first + k}
        {@const line = blame.lines[i]}
        {@const c = blame.commits[line.commit]}
        {@const uncommitted = UNCOMMITTED.test(c.oid)}
        <div class="row" class:start={starts[i]} class:picked={picked === line.commit} style:top="{i * ROW}px">
          <button
            class="who"
            title={uncommitted ? 'Not committed yet' : `${c.summary}\n${c.authorName} <${c.authorEmail}>\n${shortDate(c.time)} · ${shortSha(c.oid)}`}
            onclick={() => (picked = picked === line.commit ? null : line.commit)}
            ondblclick={() => !uncommitted && selectInMain(repoId, c.oid)}
            oncontextmenu={(e) => menu(e, line.commit)}
          >
            <span class="age" style:opacity={0.15 + 0.85 * age[line.commit]}></span>
            {#if starts[i]}
              {#if uncommitted}
                <span class="summary muted">Not committed yet</span>
              {:else}
                <span class="sha">{shortSha(c.oid)}</span>
                <span class="summary">{c.summary}</span>
                <span class="author">{c.authorName}</span>
                <span class="date">{relativeTime(c.time)}</span>
              {/if}
            {/if}
          </button>
          <span class="num" style:width="{digits + 1}ch">{i + 1}</span>
          <span class="code">{line.text}</span>
        </div>
      {/each}
    </div>
  </div>
{/if}

<style>
  .bar {
    flex: none;
    display: flex;
    align-items: center;
    gap: 10px;
    height: 40px;
    padding: 0 14px;
    border-bottom: 1px solid var(--border);
    color: var(--fg-muted);
  }
  .path {
    color: var(--fg);
    font-weight: 600;
  }
  .count {
    margin-left: auto;
    font-size: 12px;
  }
  .lines {
    flex: 1;
    min-height: 0;
    overflow: auto;
  }
  .spacer {
    position: relative;
    min-width: 100%;
  }
  .row {
    position: absolute;
    left: 0;
    right: 0;
    height: 20px;
    display: flex;
    align-items: stretch;
    font-family: var(--font-mono);
    font-size: 12px;
    line-height: 20px;
    white-space: pre;
  }
  .row.start {
    box-shadow: inset 0 1px 0 var(--border);
  }
  .row.picked {
    background: var(--row-selected);
  }
  .who {
    flex: none;
    width: 380px;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 10px 0 0;
    font: 12px var(--font-ui);
    color: var(--fg-muted);
    text-align: left;
    background: var(--bg-sidebar, transparent);
    border: none;
    border-right: 1px solid var(--border);
    border-radius: 0;
    overflow: hidden;
  }
  .who:hover {
    background: var(--bg-hover);
  }
  .age {
    flex: none;
    align-self: stretch;
    width: 4px;
    background: var(--accent);
  }
  .sha {
    flex: none;
    font-family: var(--font-mono);
    font-size: 11.5px;
  }
  .summary {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    color: var(--fg);
  }
  .summary.muted {
    color: var(--fg-muted);
    font-style: italic;
  }
  .author {
    flex: none;
    max-width: 90px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .date {
    flex: none;
    width: 64px;
    text-align: right;
  }
  .num {
    flex: none;
    padding: 0 8px 0 6px;
    text-align: right;
    color: var(--fg-faint);
    user-select: none;
  }
  .code {
    padding-right: 16px;
  }
  .error,
  .loading {
    padding: 20px;
    color: var(--fg-muted);
  }
  .error {
    color: var(--danger);
    white-space: pre-wrap;
  }
</style>
