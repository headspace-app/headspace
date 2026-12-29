<script lang="ts">
  // A file's history: every commit that changed it (following renames), newest first, and
  // the selected commit's change to the file beside it.
  import { writeText } from '../clipboard';
  import DiffView from '../diff/DiffView.svelte';
  import { relativeTime, shortDate, shortSha } from '../format';
  import * as ipc from '../ipc';
  import type { FileRevision } from '../ipc';
  import Avatar from '../ui/Avatar.svelte';
  import { popup } from '../ui/menu';
  import Splitter from '../ui/Splitter.svelte';
  import StatusBadge from '../ui/StatusBadge.svelte';
  import ToolBar from './ToolBar.svelte';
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

  // The arrow keys work at once.
  $effect(() => list?.focus());

  function menu(e: MouseEvent, r: FileRevision) {
    e.preventDefault();
    void popup([
      { label: 'Show in History', action: () => selectInMain(repoId, r.oid) },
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

<ToolBar {path}>
  {#if revisions}<span>{revisions.length} {revisions.length === 1 ? 'commit' : 'commits'}</span>{/if}
  {#if selected}
    <button class="btn" title="Who last changed each line, at the selected commit" onclick={() => void openTool({ tool: 'blame', repoId, path: selected.path, rev: selected.oid })}>Blame</button>
    <button class="btn" title="Show the selected commit in the main window" onclick={() => selectInMain(repoId, selected.oid)}>Show in History</button>
  {/if}
</ToolBar>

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
  .body {
    flex: 1;
    min-height: 0;
    display: flex;
  }
  .list {
    flex: none;
    overflow: auto;
    outline: none;
  }
  .rev {
    padding: 9px 14px 9px 18px;
  }
  .rev:hover {
    background: var(--bg-hover);
  }
  .rev.selected {
    background: var(--bg-active);
  }
  .list:focus-within .rev.selected {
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
    font-weight: 500;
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
  .diff-body {
    flex: 1;
    min-height: 0;
  }
  .message {
    margin: 0;
    padding: 20px 18px;
    color: var(--fg-muted);
  }
  .error {
    color: var(--danger);
    white-space: pre-wrap;
  }
</style>
