<script lang="ts">
  import { primaryModifier } from '../accelerator';
  // The diff of one file: inline or side by side, with changed words marked, a strip on the
  // right showing where the changes are, and a ⋯ menu with the options and its own window.
  //
  // For working-copy diffs with `actions`, hunks get Stage/Unstage/Discard buttons and lines
  // can be selected by clicking or dragging over their line numbers (Shift extends).
  import { Ellipsis, HardDrive } from '@lucide/svelte';
  import { baseName, dirName, fileSize } from '../format';
  import { popup, type MenuEntry } from '../ui/menu';
  import { SvelteSet } from 'svelte/reactivity';
  import type { Snippet } from 'svelte';
  import type { DiffLine, FileDiff, Hunk, LineAction, LineRef } from '../ipc';
  import Code from './Code.svelte';
  import ImageDiff from './ImageDiff.svelte';
  import { diffPrefs, saveDiffPrefs, stepContext } from './prefs.svelte';
  import { splitRows } from './split';
  import { loadDiff, type DiffFile, type DiffTarget } from './target';
  import { openDiffWindow } from './window';

  interface Props {
    target: DiffTarget;
    file: DiffFile;
    /** Grow with the content instead of scrolling (inline diffs in the Commit tab). */
    auto?: boolean;
    header?: boolean;
    /** Shown in its own window: no button to open another. */
    detached?: boolean;
    /** Hunk and line actions (working-copy diffs). */
    onaction?: (action: LineAction, lines: LineRef[]) => Promise<void>;
    /** Change to reload (after the file changed on disk or in the index). */
    version?: number;
    /** Shown under a line (review comments), given its old and new line numbers. */
    annotate?: Snippet<[number | null, number | null]>;
    /** A "+" on hovered lines to comment on them: `RIGHT` with the new line number, or
     *  `LEFT` with the old one for removed lines. */
    /** `other`: an unchanged line's number on the other side. */
    oncomment?: (side: 'RIGHT' | 'LEFT', line: number, other: number | null) => void;
  }
  let { target, file, auto = false, header = true, detached = false, onaction, version = 0, annotate, oncomment }: Props = $props();

  let diff = $state<FileDiff | null>(null);
  /** The file and source `diff` belongs to (not reactive: only compared). */
  let shownFor = '';
  let error = $state<string | null>(null);
  let force = $state(false);
  /** Show an LFS pointer file's text instead of the card about its large file. */
  let showPointer = $state(false);
  let body = $state<HTMLDivElement>();
  let busy = $state(false);

  $effect(() => {
    // Reload when the file, its source or the options that change the diff itself change.
    const args = [target, file.path, diffPrefs.context, diffPrefs.ignoreWhitespace, force, version] as const;
    let stale = false;
    error = null;
    // Another file (or source): drop the old diff at once, so its hunk and line actions
    // can't be applied to the new file while it loads.
    const key = JSON.stringify([target, file.path]);
    if (key !== shownFor) {
      shownFor = key;
      diff = null;
      selection.clear();
    }
    loadDiff(args[0], file, { context: args[2], ignoreWhitespace: args[3], force: args[4] })
      .then((d) => {
        if (stale) return;
        diff = d;
        selection.clear();
      })
      .catch((e) => !stale && ((diff = null), (error = String(e))));
    return () => (stale = true);
  });

  // A new file starts with the default size limit (and the LFS card) again.
  $effect(() => {
    void file.path;
    force = false;
    showPointer = false;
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

  // ---- Hunk and line actions

  const staged = $derived(target.kind === 'working' && target.staged);
  /** A pull request's patch from the hosting service: its context and whitespace are as sent. */
  const fixed = $derived(target.kind === 'patch');
  /** Which actions apply to this file's hunks and lines. */
  const lineActions = $derived.by((): LineAction[] => {
    if (!onaction || target.kind !== 'working' || !diff || diff.binary) return [];
    const whole = file.status === 'added' || file.status === 'deleted' || file.status === 'conflicted';
    if (target.staged) return whole ? [] : ['unstage'];
    if (file.status === 'untracked') return ['stage'];
    return whole ? [] : ['stage', 'discard'];
  });

  const selection = new SvelteSet<string>();
  let anchor: { line: DiffLine; order: DiffLine[] } | null = null;
  let dragging = false;

  const ref = (l: DiffLine): LineRef | null =>
    l.kind === 'added' && l.new !== null ? { kind: 'added', line: l.new }
    : l.kind === 'deleted' && l.old !== null ? { kind: 'deleted', line: l.old }
    : null;
  const key = (r: LineRef) => `${r.kind}:${r.line}`;
  const changed = (h: Hunk) => h.lines.filter((l) => l.kind !== 'context');
  const selectedIn = (h: Hunk) => changed(h).filter((l) => selection.has(key(ref(l)!)));

  /** All changed lines in display order, for range selection. */
  const order = $derived(diff ? diff.hunks.flatMap(changed) : []);

  function selectRange(from: DiffLine, to: DiffLine) {
    const a = order.indexOf(from);
    const b = order.indexOf(to);
    if (a < 0 || b < 0) return;
    for (let i = Math.min(a, b); i <= Math.max(a, b); i++) selection.add(key(ref(order[i])!));
  }

  function gutterDown(e: MouseEvent, l: DiffLine) {
    if (!lineActions.length || l.kind === 'context') return;
    e.preventDefault();
    const k = key(ref(l)!);
    if (e.shiftKey && anchor) {
      selectRange(anchor.line, l);
    } else if (primaryModifier(e)) {
      if (selection.has(k)) selection.delete(k);
      else selection.add(k);
      anchor = { line: l, order };
    } else {
      selection.clear();
      selection.add(k);
      anchor = { line: l, order };
    }
    dragging = true;
  }

  function gutterEnter(l: DiffLine) {
    if (dragging && anchor && l.kind !== 'context') selectRange(anchor.line, l);
  }

  const labels: Record<LineAction, [string, string]> = {
    stage: ['Stage Hunk', 'Stage Lines'],
    unstage: ['Unstage Hunk', 'Unstage Lines'],
    discard: ['Discard Hunk…', 'Discard Lines…'],
  };

  async function run(action: LineAction, h: Hunk) {
    const picked = selectedIn(h);
    const lines = (picked.length ? picked : changed(h)).map((l) => ref(l)!);
    if (!onaction || lines.length === 0) return;
    busy = true;
    try {
      await onaction(action, lines);
    } finally {
      busy = false;
    }
  }

  function set<K extends keyof typeof diffPrefs>(k: K, value: (typeof diffPrefs)[K]) {
    diffPrefs[k] = value;
    saveDiffPrefs();
  }

  const num = (n: number | null) => (n === null ? '' : String(n));

  let windowError = $state<string | null>(null);
  /** The header's ⋯ menu. */
  function options(e: MouseEvent) {
    const box = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const entries: MenuEntry[] = [
      { label: 'Ignore Whitespace', checked: diffPrefs.ignoreWhitespace, action: () => set('ignoreWhitespace', !diffPrefs.ignoreWhitespace) },
      { label: 'Wrap Lines', checked: diffPrefs.wrap, action: () => set('wrap', !diffPrefs.wrap) },
      { label: 'Entire File', checked: diffPrefs.context === null, action: () => set('context', diffPrefs.context === null ? 3 : null) },
      'separator',
      { label: 'More Context Lines', enabled: diffPrefs.context !== null, action: () => set('context', stepContext(diffPrefs.context, 1)) },
      { label: 'Fewer Context Lines', enabled: diffPrefs.context !== 0, action: () => set('context', stepContext(diffPrefs.context, -1)) },
    ];
    if (!detached) entries.push('separator', { label: 'Open in New Window', action: openWindow });
    void popup(entries, { x: box.left, y: box.bottom + 4 });
  }

  function openWindow() {
    windowError = null;
    openDiffWindow({ target: $state.snapshot(target), file: $state.snapshot(file) }).catch(
      (e) => (windowError = `Could not open a window: ${e}`),
    );
  }
</script>

<svelte:window onmouseup={() => (dragging = false)} />

{#snippet line(l: DiffLine | null, side: 'old' | 'new' | 'both')}
  {#if l === null}
    <div class="ln filler" class:left={side === 'old'}><span class="no"></span><span class="code"></span></div>
  {:else}
    {@const r = ref(l)}
    <div class="ln {l.kind}" class:left={side === 'old'} class:picked={r !== null && selection.has(key(r))}>
      {#if oncomment && ((side !== 'old' && l.new !== null && l.kind !== 'deleted') || (side !== 'new' && l.kind === 'deleted' && l.old !== null))}
        <button
          class="add-comment"
          title="Comment on this line"
          aria-label="Comment on this line"
          onclick={() => (l.kind === 'deleted' ? oncomment('LEFT', l.old!, null) : oncomment('RIGHT', l.new!, l.kind === 'added' ? null : l.old))}>+</button
        >
      {/if}
      <span
        class="gutter"
        class:selectable={lineActions.length > 0 && l.kind !== 'context'}
        role="presentation"
        onmousedown={(e) => gutterDown(e, l)}
        onmouseenter={() => gutterEnter(l)}
      >
        {#if side !== 'new'}<span class="no">{num(l.old)}</span>{/if}
        {#if side !== 'old'}<span class="no">{num(l.new)}</span>{/if}
      </span>
      <span class="code"><Code text={l.text} changes={l.changes} />{#if l.noNewline}<span class="eof" title="No newline at end of file">⏎̸</span>{/if}</span>
    </div>
  {/if}
{/snippet}

{#snippet hunkHead(h: Hunk, showActions: boolean)}
  <div class="hunk" class:left={!showActions}>
    <span class="hunk-text">{h.header}</span>
    {#if showActions && lineActions.length}
      {@const some = selectedIn(h).length > 0}
      <span class="hunk-actions">
        {#each lineActions as a (a)}
          <button class="tool link" class:danger={a === 'discard'} disabled={busy} onclick={() => run(a, h)}>{labels[a][some ? 1 : 0]}</button>
        {/each}
      </span>
    {/if}
  </div>
{/snippet}

<div class="diff" class:auto class:wrap={diffPrefs.wrap} class:staged style:--digits={digits}>
  {#if header}
    <header>
      <span class="path" title={file.oldPath ? `${file.oldPath} → ${file.path}` : file.path}>
        <span class="file-name">{baseName(file.path)}</span>
        <span class="dir">{#if file.oldPath}{file.oldPath} → {/if}{dirName(file.path)}</span>
      </span>
      <div class="segment" role="group" aria-label="Diff layout">
        <button class:on={!diffPrefs.split} aria-pressed={!diffPrefs.split} onclick={() => set('split', false)}>Inline</button>
        <button class:on={diffPrefs.split} aria-pressed={diffPrefs.split} title="Side by side" onclick={() => set('split', true)}>Split</button>
      </div>
      {#if !fixed}
        <button class="tool" title="Diff options" aria-label="Diff options" aria-haspopup="menu" onclick={options}><Ellipsis size={15} strokeWidth={1.8} /></button>
      {/if}
    </header>
  {/if}

  <div class="main">
    <div class="body" bind:this={body}>
      {#if windowError}<p class="note error">{windowError}</p>{/if}
      {#if error}
        <p class="note error">{error}</p>
      {:else if !diff}
        <p class="note">Loading…</p>
      {:else if diff.lfs && !showPointer}
        {@const lfs = diff.lfs}
        <div class="lfs">
          <HardDrive size={20} strokeWidth={1.5} />
          <div>
            <p class="lfs-title">Stored with Git LFS</p>
            <p>
              {#if lfs.old && lfs.new}
                {fileSize(lfs.old.size)} → {fileSize(lfs.new.size)}{#if lfs.old.oid === lfs.new.oid} (same content){/if}
              {:else if lfs.new}
                {fileSize(lfs.new.size)}{#if !lfs.old && file.status !== 'added' && file.status !== 'untracked'} (moved into Git LFS){/if}
              {:else if lfs.old}
                Was {fileSize(lfs.old.size)} in Git LFS
              {/if}
            </p>
            <p class="lfs-oid">
              {#if lfs.old}<span title="Old object">{lfs.old.oid.slice(0, 12)}</span>{/if}{#if lfs.old && lfs.new} → {/if}{#if lfs.new}<span title="New object">{lfs.new.oid.slice(0, 12)}</span>{/if}
            </p>
            <button class="btn small" onclick={() => (showPointer = true)}>Show Pointer File</button>
          </div>
        </div>
      {:else if diff.image}
        <ImageDiff {target} {file} />
      {:else if diff.binary}
        <p class="note">{fixed ? 'The server does not show the changes of this file (it is binary or too large).' : 'Binary file not shown.'}</p>
      {:else if diff.tooLarge}
        <p class="note">This diff is large. <button class="btn" onclick={() => (force = true)}>Show Diff</button></p>
      {:else if diff.hunks.length === 0}
        <p class="note">
          {#if file.status === 'renamed' || file.status === 'copied'}The file was {file.status} without changes.{:else if diffPrefs.ignoreWhitespace && !fixed}Only whitespace changed.{:else if file.status === 'untracked' || file.status === 'added'}The file is empty.{:else}No changes to show.{/if}
        </p>
      {:else if diffPrefs.split}
        <div class="rows split">
          {#each split as r, i (i)}
            {#if r.kind === 'hunk'}
              {@render hunkHead(diff.hunks[r.index], false)}{@render hunkHead(diff.hunks[r.index], true)}
            {:else}
              {@render line(r.left, 'old')}{@render line(r.right, 'new')}
              {#if annotate}<div class="note-row">{@render annotate(r.left?.old ?? null, r.right?.new ?? null)}</div>{/if}
            {/if}
          {/each}
        </div>
      {:else}
        <div class="rows">
          {#each diff.hunks as h, hi (hi)}
            {@render hunkHead(h, true)}
            {#each h.lines as l, li (li)}{@render line(l, 'both')}{#if annotate}{@render annotate(l.old, l.new)}{/if}{/each}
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
    height: 42px;
    padding: 0 12px 0 18px;
    background: var(--bg);
  }
  .path {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: baseline;
    gap: 8px;
    white-space: nowrap;
  }
  .file-name,
  .dir {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .file-name {
    font-weight: 600;
  }
  .dir {
    flex: 0 9999 auto;
    font-size: 12px;
    color: var(--fg-muted);
  }
  .segment {
    flex: none;
    display: flex;
    padding: 2px;
    background: var(--bg-field);
    border-radius: 7px;
  }
  .segment button {
    height: 22px;
    padding: 0 9px;
    font: inherit;
    font-size: 12px;
    color: var(--fg-muted);
    background: none;
    border: none;
    border-radius: 5px;
  }
  .segment button:hover {
    color: var(--fg);
  }
  .segment button.on {
    font-weight: 500;
    color: var(--fg);
    background: var(--bg-segment);
    box-shadow: 0 1px 2px rgb(0 0 0 / 0.12);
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
  .split .ln,
  .split .hunk {
    min-width: 0;
    overflow: hidden;
  }
  .split > .left {
    border-right: 1px solid var(--border);
  }
  .note-row {
    grid-column: 1 / -1;
  }
  .note-row:empty {
    display: none;
  }
  .ln {
    position: relative;
    display: flex;
    min-height: 20px;
  }
  .add-comment {
    position: absolute;
    left: 2px;
    top: 1px;
    z-index: 1;
    display: none;
    width: 18px;
    height: 18px;
    padding: 0;
    font: 600 13px/18px var(--font-ui);
    color: #fff;
    background: var(--accent);
    border: none;
    border-radius: 4px;
  }
  .ln:hover .add-comment {
    display: block;
  }
  .gutter {
    flex: none;
    display: flex;
    user-select: none;
    -webkit-user-select: none;
  }
  .gutter.selectable {
    cursor: pointer;
  }
  .gutter.selectable:hover {
    background: color-mix(in srgb, var(--accent) 15%, transparent);
  }
  .no {
    width: calc(var(--digits) * 1ch + 12px);
    padding-right: 6px;
    text-align: right;
    color: var(--fg-faint);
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
  /* Selected lines: an accent bar in the gutter and a stronger tint. */
  .ln.picked .gutter {
    color: var(--accent-fg);
    background: var(--accent);
  }
  .ln.picked .gutter .no {
    color: inherit;
  }
  .ln.picked.added {
    background: var(--diff-add-word);
  }
  .ln.picked.deleted {
    background: var(--diff-del-word);
  }
  .filler {
    background: repeating-linear-gradient(-45deg, transparent 0 4px, var(--bg-hover) 4px 6px);
  }
  .hunk {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 30px;
    padding: 0 12px 0 18px;
    color: var(--diff-hunk);
    background: var(--bg-sidebar);
    font-family: var(--font-mono);
  }
  .hunk-text {
    flex: 1;
    min-width: 0;
    white-space: pre;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  /* In view however far the lines go. */
  .hunk-actions {
    position: sticky;
    right: 8px;
    flex: none;
    display: flex;
    background: var(--bg-sidebar);
    gap: 4px;
    font-family: var(--font-ui);
    user-select: none;
    -webkit-user-select: none;
  }
  .hunk-actions button {
    height: 24px;
  }
  .hunk-actions .danger {
    color: var(--danger);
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
  .lfs {
    display: flex;
    gap: 12px;
    margin: 24px auto;
    max-width: 420px;
    padding: 14px 16px;
    font-family: var(--font-ui);
    color: var(--fg-muted);
    background: var(--bg-chip);
    border: 1px solid var(--border);
    border-radius: 8px;
  }
  .lfs p {
    margin: 0 0 6px;
  }
  .lfs .lfs-title {
    font-weight: 600;
    color: var(--fg);
  }
  .lfs-oid {
    font: 11.5px var(--font-mono);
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
