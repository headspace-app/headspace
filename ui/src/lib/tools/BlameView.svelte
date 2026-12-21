<script lang="ts">
  // Blame: every line of a file with the commit that last changed it. Lines from the same
  // commit in a row share one label; a bar shows how old the commit is in this file.
  // Clicking a label highlights all its lines; the menu shows it in the main window. The ↶
  // button on a label blames the file as it was before that commit, in this window (through
  // renames), keeping the line in view; Back and Forward retrace the steps.
  import { ArrowLeft, ArrowRight, FileClock, History } from '@lucide/svelte';
  import { tick } from 'svelte';
  import { writeText } from '../clipboard';
  import { relativeTime, shortDate, shortSha } from '../format';
  import * as ipc from '../ipc';
  import type { Blame, BlameCommit } from '../ipc';
  import { popup } from '../ui/menu';
  import { ages, runStarts, UNCOMMITTED } from './blame';
  import { selectInMain } from './windows';

  const ROW = 20;
  const OVERSCAN = 20;

  let { repoId, path, rev }: { repoId: number; path: string; rev: string | null } = $props();

  /** Where the window is: a file at a revision, the line to show, and what led here. */
  type At = { path: string; rev: string | null; line: number | null; before: string | null };
  // svelte-ignore state_referenced_locally
  let at = $state<At>({ path, rev, line: null, before: null });
  let back = $state<At[]>([]);
  let forward = $state<At[]>([]);

  let blame = $state<Blame | null>(null);
  let error = $state<string | null>(null);
  let picked = $state<number | null>(null);
  let flash = $state<number | null>(null);
  let scrollTop = $state(0);
  let viewHeight = $state(0);
  let el = $state<HTMLDivElement>();

  $effect(() => {
    const { path, rev, line } = at;
    let stale = false;
    blame = null;
    error = null;
    picked = null;
    ipc
      .repoBlame(repoId, path, rev)
      .then(async (b) => {
        if (stale) return;
        blame = b;
        await tick();
        if (el) {
          const target = line === null ? 0 : Math.min(line, b.lines.length) - 1;
          el.scrollTop = line === null ? 0 : Math.max(0, target * ROW - el.clientHeight / 2);
          scrollTop = el.scrollTop;
          flash = line === null ? null : target;
        }
      })
      .catch((e) => !stale && (error = String(e)));
    return () => (stale = true);
  });

  /** Remember where we are (and the line in the middle of the view) before moving on. */
  const here = (): At => ({ ...at, line: Math.round((scrollTop + viewHeight / 2) / ROW) || null });

  function go(next: At) {
    back.push(here());
    forward = [];
    at = next;
  }

  function goBack() {
    const prev = back.pop();
    if (!prev) return;
    forward.push(here());
    at = prev;
  }

  function goForward() {
    const next = forward.pop();
    if (!next) return;
    back.push(here());
    at = next;
  }

  /** Blame the file as it was before commit `c`, keeping line `line` (of `c`'s version) in view. */
  function blameBefore(c: BlameCommit, line: number) {
    if (c.previous) go({ path: c.previous.path, rev: c.previous.oid, line, before: c.oid });
  }

  const starts = $derived(blame ? runStarts(blame) : []);
  const age = $derived(blame ? ages(blame) : []);
  const count = $derived(blame?.lines.length ?? 0);
  const first = $derived(Math.max(0, Math.floor(scrollTop / ROW) - OVERSCAN));
  const last = $derived(Math.min(count, Math.ceil((scrollTop + viewHeight) / ROW) + OVERSCAN));
  const digits = $derived(String(count).length);

  function menu(e: MouseEvent, index: number, line: number) {
    e.preventDefault();
    const c = blame!.commits[index];
    if (UNCOMMITTED.test(c.oid)) return;
    void popup([
      { label: 'Show in Commits', action: () => selectInMain(repoId, c.oid) },
      { label: 'Blame Before This Commit', enabled: !!c.previous, action: () => blameBefore(c, line) },
      'separator',
      { label: 'Copy SHA', action: () => void writeText(c.oid) },
      { label: 'Copy Subject', action: () => void writeText(c.summary) },
    ]);
  }

  function keydown(e: KeyboardEvent) {
    const mod = e.metaKey || e.altKey;
    if (mod && e.key === 'ArrowLeft') goBack();
    else if (mod && e.key === 'ArrowRight') goForward();
    else return;
    e.preventDefault();
  }
</script>

<svelte:window onkeydown={keydown} />

<header class="bar">
  <div class="nav">
    <button title="Back" aria-label="Back" disabled={!back.length} onclick={goBack}><ArrowLeft size={15} /></button>
    <button title="Forward" aria-label="Forward" disabled={!forward.length} onclick={goForward}><ArrowRight size={15} /></button>
  </div>
  <FileClock size={15} />
  <span class="path">{at.path}</span>
  <span class="at">
    {#if at.rev === null}Working copy
    {:else if at.before}Before {shortSha(at.before)}
    {:else if at.rev.endsWith('^')}Before {shortSha(at.rev.slice(0, -1))}
    {:else}At {shortSha(at.rev)}{/if}
  </span>
  {#if blame}<span class="count">{blame.commits.length} {blame.commits.length === 1 ? 'commit' : 'commits'}</span>{/if}
</header>

{#if error}
  <p class="error">{error}</p>
{:else if !blame}
  <p class="loading">Reading history…</p>
{:else}
  <div class="lines" bind:this={el} bind:clientHeight={viewHeight} onscroll={(e) => (scrollTop = e.currentTarget.scrollTop)}>
    <div class="spacer" style:height="{count * ROW}px">
      {#each { length: last - first } as _, k (first + k)}
        {@const i = first + k}
        {@const line = blame.lines[i]}
        {@const c = blame.commits[line.commit]}
        {@const uncommitted = UNCOMMITTED.test(c.oid)}
        <div class="row" class:start={starts[i]} class:picked={picked === line.commit} class:flash={flash === i} style:top="{i * ROW}px">
          <button
            class="who"
            title={uncommitted ? 'Not committed yet' : `${c.summary}\n${c.authorName} <${c.authorEmail}>\n${shortDate(c.time)} · ${shortSha(c.oid)}`}
            onclick={() => (picked = picked === line.commit ? null : line.commit)}
            ondblclick={() => !uncommitted && selectInMain(repoId, c.oid)}
            oncontextmenu={(e) => menu(e, line.commit, line.originalLine)}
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
          {#if !uncommitted}
            <button
              class="before"
              title={c.previous ? `Blame before ${shortSha(c.oid)}: this line as it was then` : `${shortSha(c.oid)} added the file`}
              aria-label="Blame before this commit"
              disabled={!c.previous}
              onclick={() => blameBefore(c, line.originalLine)}><History size={13} /></button
            >
          {/if}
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
  .row.flash {
    animation: flash 1.6s ease-out;
  }
  @keyframes flash {
    from {
      background: color-mix(in srgb, var(--accent) 30%, transparent);
    }
  }
  .before {
    position: absolute;
    left: 354px;
    top: 2px;
    display: none;
    padding: 2px;
    color: var(--fg-muted);
    background: var(--bg-hover);
    border: none;
    border-radius: 4px;
  }
  .row:hover .before {
    display: flex;
  }
  .before:hover:not(:disabled) {
    color: var(--fg);
    background: var(--bg-active);
  }
  .before:disabled {
    opacity: 0.4;
  }
  .nav {
    display: flex;
    gap: 2px;
  }
  .nav button {
    display: flex;
    padding: 3px;
    color: var(--fg-muted);
    background: none;
    border: none;
    border-radius: 5px;
  }
  .nav button:hover:not(:disabled) {
    color: var(--fg);
    background: var(--bg-hover);
  }
  .nav button:disabled {
    opacity: 0.35;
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
