<script lang="ts">
  // A file's history: every commit that changed it (following renames), newest first, and
  // the selected commit's change to the file beside it.
  import { History } from '@lucide/svelte';
  import { writeText } from '../clipboard';
  import DiffView from '../diff/DiffView.svelte';
  import { relativeTime, shortDate, shortSha } from '../format';
  import * as ipc from '../ipc';
  import type { FileRevision } from '../ipc';
  import Avatar from '../ui/Avatar.svelte';
  import { popup } from '../ui/menu';
  import Splitter from '../ui/Splitter.svelte';
  import StatusBadge from '../ui/StatusBadge.svelte';
  import { openTool, selectInMain } from './windows';

  let { repoId, path }: { repoId: number; path: string } = $props();

  let revisions = $state<FileRevision[] | null>(null);
  let error = $state<string | null>(null);
  let index = $state(0);
  let width = $state(340);
  let list = $state<HTMLDivElement>();

  $effect(() => {
    let stale = false;
    ipc
      .repoFileHistory(repoId, path, null)
      .then((r) => !stale && (revisions = r))
      .catch((e) => !stale && (error = String(e)));
    return () => (stale = true);
  });

  const selected = $derived(revisions?.[index] ?? null);

  function menu(e: MouseEvent, r: FileRevision) {
    e.preventDefault();
    void popup([
      { label: 'Show in Commits', action: () => selectInMain(repoId, r.oid) },
      { label: 'Blame at This Commit', action: () => void openTool({ tool: 'blame', repoId, path: r.path, rev: r.oid }) },
      'separator',
      { label: 'Copy SHA', action: () => void writeText(r.oid) },
    ]);
  }

  function keydown(e: KeyboardEvent) {
    if (!revisions) return;
    const next = e.key === 'ArrowDown' ? index + 1 : e.key === 'ArrowUp' ? index - 1 : null;
    if (next === null) return;
    e.preventDefault();
    index = Math.max(0, Math.min(revisions.length - 1, next));
    list?.querySelectorAll('.rev')[index]?.scrollIntoView({ block: 'nearest' });
  }
</script>

<header class="bar">
  <History size={15} />
  <span class="path">{path}</span>
  {#if revisions}<span class="count">{revisions.length} {revisions.length === 1 ? 'commit' : 'commits'}</span>{/if}
</header>

{#if error}
  <p class="message error">{error}</p>
{:else if !revisions}
  <p class="message">Reading history…</p>
{:else if revisions.length === 0}
  <p class="message">No commits change this file.</p>
{:else}
  <div class="body">
    <div class="list" style:width="{width}px" bind:this={list} role="listbox" tabindex="0" aria-label="Commits" onkeydown={keydown}>
      {#each revisions as r, i (r.oid)}
        <div
          class="rev"
          class:selected={i === index}
          role="option"
          tabindex="-1"
          aria-selected={i === index}
          onmousedown={() => (index = i)}
          oncontextmenu={(e) => menu(e, r)}
        >
          <div class="line1">
            <span class="summary" title={r.summary}>{r.summary}</span>
            <StatusBadge status={r.status} />
          </div>
          <div class="line2">
            <Avatar name={r.authorName} email={r.authorEmail} size={14} />
            <span class="author">{r.authorName}</span>
            <span class="sha">{shortSha(r.oid)}</span>
            <span class="date" title={shortDate(r.time)}>{relativeTime(r.time)}</span>
          </div>
          {#if r.oldPath}<div class="renamed" title="{r.oldPath} → {r.path}">from {r.oldPath}</div>{/if}
        </div>
      {/each}
    </div>
    <Splitter axis="x" size={width} min={220} max={640} onchange={(s) => (width = s)} />
    <div class="diff">
      {#if selected}
        <div class="actions">
          <span class="where">{selected.path}{#if selected.path !== path}<span class="muted"> (then)</span>{/if}</span>
          <button class="btn small" onclick={() => void openTool({ tool: 'blame', repoId, path: selected.path, rev: selected.oid })}>Blame</button>
          <button class="btn small" onclick={() => selectInMain(repoId, selected.oid)}>Show in Commits</button>
        </div>
        {#key selected.oid}
          <div class="diff-body">
            <DiffView
              target={{ kind: 'commit', repoId, oid: selected.oid }}
              file={{ path: selected.path, oldPath: selected.oldPath, status: selected.status }}
              detached
            />
          </div>
        {/key}
      {/if}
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
  .body {
    flex: 1;
    min-height: 0;
    display: flex;
  }
  .list {
    flex: none;
    overflow: auto;
    outline: none;
    background: var(--bg-sidebar);
  }
  .rev {
    padding: 7px 12px;
    border-bottom: 1px solid var(--border);
  }
  .rev:hover {
    background: var(--bg-hover);
  }
  .rev.selected {
    background: var(--row-selected);
  }
  .line1,
  .line2 {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }
  .summary {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .line2 {
    margin-top: 3px;
    font-size: 12px;
    color: var(--fg-muted);
  }
  .author {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .sha {
    font-family: var(--font-mono);
    font-size: 11.5px;
  }
  .renamed {
    margin-top: 2px;
    font-size: 11.5px;
    color: var(--fg-muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .diff {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .actions {
    flex: none;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 12px;
    border-bottom: 1px solid var(--border);
  }
  .where {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 12px;
  }
  .muted {
    color: var(--fg-muted);
  }
  .diff-body {
    flex: 1;
    min-height: 0;
  }
  .message {
    padding: 20px;
    color: var(--fg-muted);
  }
  .error {
    color: var(--danger);
    white-space: pre-wrap;
  }
</style>
