<script lang="ts">
  // The diff of one file in a commit: inline or side by side, with changed words marked, a
  // strip on the right showing where the changes are, and a button to open it in its own
  // window.
  import {
    ChevronsDownUp,
    ChevronsUpDown,
    Columns2,
    File,
    Maximize2,
    ScrollText,
    Space,
    TextWrap,
  } from '@lucide/svelte';
  import * as ipc from '../ipc';
  import type { DiffLine, FileChange, FileDiff } from '../ipc';
  import Code from './Code.svelte';
  import ImageDiff from './ImageDiff.svelte';
  import { diffPrefs, saveDiffPrefs, stepContext } from './prefs.svelte';
  import { splitRows } from './split';
  import { openDiffWindow } from './window';

  interface Props {
    repoId: number;
    oid: string;
    file: FileChange;
    /** Grow with the content instead of scrolling (inline diffs in the Commit tab). */
    auto?: boolean;
    header?: boolean;
    /** Shown in its own window: no button to open another. */
    detached?: boolean;
  }
  let { repoId, oid, file, auto = false, header = true, detached = false }: Props = $props();

  let diff = $state<FileDiff | null>(null);
  let error = $state<string | null>(null);
  let force = $state(false);
  let body = $state<HTMLDivElement>();

  $effect(() => {
    // Reload when the file or the options that change the diff itself change.
    const args = [repoId, oid, file.path, diffPrefs.context, diffPrefs.ignoreWhitespace, force] as const;
    let stale = false;
    error = null;
    ipc
      .repoFileDiff(args[0], args[1], args[2], {
        context: args[3],
        ignoreWhitespace: args[4],
        force: args[5],
      })
      .then((d) => !stale && (diff = d))
      .catch((e) => !stale && ((diff = null), (error = String(e))));
    return () => (stale = true);
  });

  // A new file starts with the default size limit again.
  $effect(() => {
    void file.path;
    force = false;
  });

  const split = $derived(diff ? splitRows(diff.hunks) : []);
  const digits = $derived(
    diff ? String(Math.max(1, ...diff.hunks.map((h) => Math.max(h.oldStart + h.oldLines, h.newStart + h.newLines)))).length : 1,
  );

  /** Where changes are, as fractions of the diff's height, merged into blocks. */
  const marks = $derived.by(() => {
    if (!diff) return [];
    const kinds: (DiffLine['kind'] | 'hunk')[] = [];
    if (diffPrefs.split) {
      for (const r of split) {
        kinds.push(r.kind === 'hunk' ? 'hunk' : r.left?.kind === 'deleted' ? 'deleted' : r.right?.kind === 'added' ? 'added' : 'context');
      }
    } else {
      for (const h of diff.hunks) kinds.push('hunk', ...h.lines.map((l) => l.kind));
    }
    const out: { top: number; height: number; kind: string }[] = [];
    kinds.forEach((k, i) => {
      if (k !== 'added' && k !== 'deleted') return;
      const last = out[out.length - 1];
      const top = i / kinds.length;
      if (last && last.kind === k && Math.abs(last.top + last.height - top) < 1e-9) last.height += 1 / kinds.length;
      else out.push({ top, height: 1 / kinds.length, kind: k });
    });
    return out;
  });

  function set<K extends keyof typeof diffPrefs>(key: K, value: (typeof diffPrefs)[K]) {
    diffPrefs[key] = value;
    saveDiffPrefs();
  }

  const num = (n: number | null) => (n === null ? '' : String(n));

  let windowError = $state<string | null>(null);
  function openWindow() {
    windowError = null;
    openDiffWindow({ repoId, oid, file: $state.snapshot(file) }).catch(
      (e) => (windowError = `Could not open a window: ${e}`),
    );
  }
</script>

{#snippet line(l: DiffLine | null, side: 'old' | 'new' | 'both')}
  {#if l === null}
    <div class="ln filler"><span class="no"></span><span class="code"></span></div>
  {:else}
    <div class="ln {l.kind}">
      {#if side !== 'new'}<span class="no">{num(l.old)}</span>{/if}
      {#if side !== 'old'}<span class="no">{num(l.new)}</span>{/if}
      <span class="code"><Code text={l.text} changes={l.changes} />{#if l.noNewline}<span class="eof" title="No newline at end of file">⏎̸</span>{/if}</span>
    </div>
  {/if}
{/snippet}

<div class="diff" class:auto class:wrap={diffPrefs.wrap} style:--digits={digits}>
  {#if header}
    <header>
      <span class="path" title={file.oldPath ? `${file.oldPath} → ${file.path}` : file.path}>
        <File size={13} />
        {#if file.oldPath}<span class="old-path">{file.oldPath} →</span>{/if}
        {file.path}
      </span>
      <span class="tools">
        <button title="Ignore whitespace" class:on={diffPrefs.ignoreWhitespace} onclick={() => set('ignoreWhitespace', !diffPrefs.ignoreWhitespace)}><Space size={14} /></button>
        <button title="Wrap lines" class:on={diffPrefs.wrap} onclick={() => set('wrap', !diffPrefs.wrap)}><TextWrap size={14} /></button>
        <button title="Fewer context lines" disabled={diffPrefs.context === 0} onclick={() => set('context', stepContext(diffPrefs.context, -1))}><ChevronsDownUp size={14} /></button>
        <button title="More context lines" disabled={diffPrefs.context === null} onclick={() => set('context', stepContext(diffPrefs.context, 1))}><ChevronsUpDown size={14} /></button>
        <button title="Entire file" class:on={diffPrefs.context === null} onclick={() => set('context', diffPrefs.context === null ? 3 : null)}><ScrollText size={14} /></button>
        <button title="Side by side" class:on={diffPrefs.split} onclick={() => set('split', !diffPrefs.split)}><Columns2 size={14} /></button>
        {#if !detached}
          <button title="Open in New Window" onclick={openWindow}><Maximize2 size={14} /></button>
        {/if}
      </span>
    </header>
  {/if}

  <div class="main">
    <div class="body" bind:this={body}>
      {#if windowError}<p class="note error">{windowError}</p>{/if}
      {#if error}
        <p class="note error">{error}</p>
      {:else if !diff}
        <p class="note">Loading…</p>
      {:else if diff.image}
        <ImageDiff {repoId} {oid} {file} />
      {:else if diff.binary}
        <p class="note">Binary file not shown.</p>
      {:else if diff.tooLarge}
        <p class="note">This diff is large. <button class="btn" onclick={() => (force = true)}>Show Diff</button></p>
      {:else if diff.hunks.length === 0}
        <p class="note">
          {#if file.status === 'renamed' || file.status === 'copied'}The file was {file.status} without changes.{:else if diffPrefs.ignoreWhitespace}Only whitespace changed.{:else}No changes to show.{/if}
        </p>
      {:else if diffPrefs.split}
        <div class="rows split">
          {#each split as r, i (i)}
            {#if r.kind === 'hunk'}
              <div class="hunk">{r.header}</div><div class="hunk">{r.header}</div>
            {:else}
              {@render line(r.left, 'old')}{@render line(r.right, 'new')}
            {/if}
          {/each}
        </div>
      {:else}
        <div class="rows">
          {#each diff.hunks as h, hi (hi)}
            <div class="hunk">{h.header}</div>
            {#each h.lines as l, li (li)}{@render line(l, 'both')}{/each}
          {/each}
        </div>
      {/if}
    </div>
    {#if !auto && marks.length}
      <div class="overview" aria-hidden="true">
        {#each marks as m, i (i)}
          <button
            class="mark {m.kind}"
            style:top="{m.top * 100}%"
            style:height="max(3px, {m.height * 100}%)"
            onclick={() => body && (body.scrollTop = m.top * body.scrollHeight - body.clientHeight / 3)}
            tabindex="-1"
            aria-label="Go to change"
          ></button>
        {/each}
      </div>
    {/if}
  </div>
</div>

<style>
  .diff {
    height: 100%;
    display: flex;
    flex-direction: column;
    min-width: 0;
    background: var(--bg);
  }
  .diff.auto {
    height: auto;
  }
  header {
    flex: none;
    display: flex;
    align-items: center;
    gap: 8px;
    height: 30px;
    padding: 0 8px 0 12px;
    border-bottom: 1px solid var(--border);
    background: var(--bg);
  }
  .path {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
    color: var(--fg-muted);
  }
  .old-path {
    opacity: 0.75;
  }
  .tools {
    display: flex;
    gap: 2px;
  }
  .tools button {
    display: flex;
    padding: 4px;
    color: var(--fg-muted);
    background: none;
    border: none;
    border-radius: 4px;
  }
  .tools button:hover:not(:disabled) {
    background: var(--bg-hover);
  }
  .tools button.on {
    color: var(--accent);
  }
  .tools button:disabled {
    opacity: 0.35;
  }
  .main {
    flex: 1;
    min-height: 0;
    display: flex;
  }
  .body {
    flex: 1;
    min-width: 0;
    overflow: auto;
    user-select: text;
    -webkit-user-select: text;
    cursor: text;
  }
  .auto .body {
    overflow: visible;
  }
  .rows {
    min-width: fit-content;
    font: 12px/20px var(--font-mono);
  }
  .rows.split {
    display: grid;
    grid-template-columns: 1fr 1fr;
    min-width: 0;
  }
  .split .ln {
    min-width: 0;
    overflow: hidden;
  }
  .split .ln:nth-child(odd) {
    border-right: 1px solid var(--border);
  }
  .ln {
    display: flex;
    min-height: 20px;
  }
  .no {
    flex: none;
    width: calc(var(--digits) * 1ch + 12px);
    padding-right: 6px;
    text-align: right;
    color: var(--fg-faint);
    user-select: none;
    -webkit-user-select: none;
  }
  .ln .no:last-of-type {
    border-right: 1px solid var(--border);
  }
  .code {
    flex: 1;
    padding: 0 12px 0 8px;
    white-space: pre;
    tab-size: 4;
  }
  .wrap .code {
    white-space: pre-wrap;
    word-break: break-all;
  }
  .added {
    background: var(--diff-add-bg);
    --word: var(--diff-add-word);
  }
  .deleted {
    background: var(--diff-del-bg);
    --word: var(--diff-del-word);
  }
  .filler {
    background: repeating-linear-gradient(-45deg, transparent 0 4px, var(--bg-hover) 4px 6px);
  }
  .hunk {
    padding: 2px 12px;
    color: var(--diff-hunk);
    white-space: pre;
    overflow: hidden;
    text-overflow: ellipsis;
    border-top: 1px solid var(--border);
    background: var(--bg);
  }
  .hunk:first-child,
  .split .hunk:nth-child(2) {
    border-top: none;
  }
  .eof {
    margin-left: 4px;
    color: var(--danger);
  }
  .note {
    margin: 24px;
    color: var(--fg-muted);
    text-align: center;
    font-family: var(--font-ui);
  }
  .note.error {
    color: var(--danger);
  }
  .overview {
    position: relative;
    flex: none;
    width: 10px;
    border-left: 1px solid var(--border);
  }
  .mark {
    position: absolute;
    left: 2px;
    right: 2px;
    padding: 0;
    border: none;
    border-radius: 1px;
  }
  .mark.added {
    background: var(--status-added);
  }
  .mark.deleted {
    background: var(--status-deleted);
  }
</style>
