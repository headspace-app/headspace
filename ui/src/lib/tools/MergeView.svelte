<script lang="ts">
  // The conflict resolver, a three-pane merge tool: ours and theirs side by side (one
  // scroll, so they stay aligned), with a checkbox on every conflicting line; the result
  // below shows the file the checked lines make. Lines are kept ours-first unless a
  // conflict is switched to theirs-first; "Keep neither" resolves one with no lines. The
  // result can be edited by hand once every conflict is resolved. Saving writes the file
  // and marks it resolved (stages it).
  import { ArrowDownUp, ChevronDown, ChevronUp, GitMerge } from '@lucide/svelte';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { sideLabels } from '../changes/operation';
  import * as ipc from '../ipc';
  import { confirmAction } from '../ui/confirm';
  import {
    contextRows,
    emptyPick,
    isResolved,
    parseConflicts,
    pickSide,
    resolveConflicts,
    resultLines,
    type Conflict,
    type Pick,
    type Segment,
    type Side,
  } from '../merge/merge';

  let { repoId, path }: { repoId: number; path: string } = $props();

  let segments = $state<Segment[] | null>(null);
  let picks = $state<Pick[]>([]);
  let labels = $state({ ours: 'Ours', theirs: 'Theirs' });
  let error = $state<string | null>(null);
  let saving = $state(false);
  /** The result as edited by hand; null while it follows the checkboxes. */
  let edited = $state<string | null>(null);
  let panes = $state<HTMLDivElement>();

  $effect(() => {
    ipc
      .repoReadFile(repoId, path)
      .then((text) => {
        const s = parseConflicts(text);
        segments = s;
        picks = s.filter((x) => x.kind === 'conflict').map((c) => emptyPick(c as Conflict));
      })
      .catch((e) => (error = String(e)));
    ipc
      .repoOperation(repoId)
      .then((op) => (labels = sideLabels(op)))
      .catch(() => {});
  });

  /** Each segment with its conflict number (for conflicts). */
  const parts = $derived.by(() => {
    let n = 0;
    return (segments ?? []).map((s, i) => ({ s, i, n: s.kind === 'conflict' ? n++ : -1 }));
  });
  const total = $derived(picks.length);
  const left = $derived(picks.filter((p) => !isResolved(p)).length);
  const resolved = $derived(segments ? resolveConflicts(segments, picks) : null);
  const result = $derived(edited ?? resolved);
  const preview = $derived(segments ? resultLines(segments, picks) : []);

  const show = (line: string) => line.replace(/\r?\n$/, '') || ' ';

  function toggle(n: number, side: Side, i: number) {
    edited = null;
    picks[n][side][i] = !picks[n][side][i];
    picks[n].neither = false;
  }

  function toggleSide(n: number, side: Side, c: Conflict) {
    edited = null;
    const all = picks[n][side].every(Boolean);
    picks[n][side] = c[side].map(() => !all);
    picks[n].neither = false;
  }

  function neither(n: number, c: Conflict) {
    edited = null;
    picks[n] = { ...emptyPick(c), neither: !picks[n].neither };
  }

  function all(side: Side) {
    edited = null;
    picks = parts.filter((p) => p.n >= 0).map((p) => pickSide(p.s as Conflict, side));
  }

  /** Scroll to the next (or previous) unresolved conflict, or the next one. */
  function goto(back: boolean) {
    const chunks = [...(panes?.querySelectorAll<HTMLElement>('[data-conflict]') ?? [])];
    if (!chunks.length || !panes) return;
    const top = panes.scrollTop + 8;
    const ordered = back ? chunks.filter((c) => c.offsetTop < top - 16).reverse() : chunks.filter((c) => c.offsetTop > top);
    const unresolved = ordered.find((c) => !isResolved(picks[Number(c.dataset.conflict)]));
    const target = unresolved ?? ordered[0] ?? (back ? chunks[chunks.length - 1] : chunks[0]);
    panes.scrollTo({ top: target.offsetTop - 40, behavior: 'smooth' });
  }

  function reveal(n: number) {
    const el = panes?.querySelector<HTMLElement>(`[data-conflict="${n}"]`);
    if (el && panes) panes.scrollTo({ top: el.offsetTop - 40, behavior: 'smooth' });
  }

  async function save() {
    if (result === null) return;
    if (/^(<<<<<<<|>>>>>>>) /m.test(result)) {
      const ok = await confirmAction('The result still contains conflict markers. Save it and mark it resolved anyway?', 'Save');
      if (!ok) return;
    }
    saving = true;
    error = null;
    try {
      await ipc.repoResolveFile(repoId, path, result);
      await getCurrentWindow().close();
    } catch (e) {
      error = String(e);
    } finally {
      saving = false;
    }
  }
</script>

<header class="bar">
  <GitMerge size={15} />
  <span class="path">{path}</span>
  {#if segments && total}
    <button class="icon" title="Previous conflict" aria-label="Previous conflict" onclick={() => goto(true)}><ChevronUp size={15} /></button>
    <button class="icon" title="Next conflict" aria-label="Next conflict" onclick={() => goto(false)}><ChevronDown size={15} /></button>
    <span class="left" class:done={left === 0}>{left === 0 ? 'All conflicts resolved' : `${left} of ${total} ${total === 1 ? 'conflict' : 'conflicts'} left`}</span>
    <button class="btn small" onclick={() => all('ours')}>Take All Ours</button>
    <button class="btn small" onclick={() => all('theirs')}>Take All Theirs</button>
  {/if}
</header>

{#if error}<p class="message error">{error}</p>{/if}

{#if segments && total === 0}
  <p class="message">This file has no conflict markers. Close this window and use Mark as Resolved, or Take Ours / Take Theirs.</p>
{:else if segments}
  <div class="body">
    <div class="panes" bind:this={panes}>
      <div class="heads">
        <div class="head ours">{labels.ours}</div>
        <div class="head theirs">{labels.theirs}</div>
      </div>
      {#each parts as { s, i, n } (i)}
        {#if s.kind === 'text'}
          {#each contextRows(s.lines, i > 0, i < parts.length - 1) as row, r (r)}
            {#if 'gap' in row}
              <div class="gap">⋯ {row.gap} unchanged {row.gap === 1 ? 'line' : 'lines'}</div>
            {:else}
              <div class="pair">
                <div class="cell same">{show(row.line)}</div>
                <div class="cell same">{show(row.line)}</div>
              </div>
            {/if}
          {/each}
        {:else}
          {@const p = picks[n]}
          {@const done = isResolved(p)}
          <div class="chunk" class:done data-conflict={n}>
            <div class="chunk-head">
              {#each ['ours', 'theirs'] as const as side (side)}
                {@const sel = p[side]}
                <label class="side-head {side}">
                  <input
                    type="checkbox"
                    checked={sel.length > 0 && sel.every(Boolean)}
                    indeterminate={sel.some(Boolean) && !sel.every(Boolean)}
                    disabled={sel.length === 0}
                    onchange={() => toggleSide(n, side, s)}
                  />
                  <span>Conflict {n + 1} · {side === 'ours' ? 'all of ours' : 'all of theirs'}</span>
                  {#if side === 'theirs'}
                    <span class="chunk-actions">
                      <button
                        class="mini"
                        class:on={p.theirsFirst}
                        aria-pressed={p.theirsFirst}
                        title="Put the checked lines of theirs before ours"
                        onclick={(e) => {
                          e.preventDefault();
                          edited = null;
                          p.theirsFirst = !p.theirsFirst;
                        }}><ArrowDownUp size={12} /> Theirs first</button
                      >
                      <button
                        class="mini"
                        class:on={p.neither}
                        aria-pressed={p.neither}
                        title="Resolve by keeping no lines from either side"
                        onclick={(e) => {
                          e.preventDefault();
                          neither(n, s);
                        }}>Keep neither</button
                      >
                    </span>
                  {/if}
                </label>
              {/each}
            </div>
            {#each { length: Math.max(s.ours.length, s.theirs.length, 1) } as _, k (k)}
              <div class="pair">
                {#each ['ours', 'theirs'] as const as side (side)}
                  {#if k < s[side].length}
                    <label class="cell line {side}" class:kept={p[side][k]}>
                      <input type="checkbox" checked={p[side][k]} onchange={() => toggle(n, side, k)} />
                      <span class="text">{show(s[side][k])}</span>
                    </label>
                  {:else}
                    <div class="cell filler {side}">{k === 0 ? '(no lines)' : ''}</div>
                  {/if}
                {/each}
              </div>
            {/each}
          </div>
        {/if}
      {/each}
    </div>

    <div class="result">
      <div class="result-head">
        <span class="title">Result</span>
        {#if edited !== null}
          <span class="muted">Edited by hand</span>
          <button class="link" onclick={() => (edited = null)}>Back to checkboxes</button>
        {:else if resolved !== null}
          <button class="link" onclick={() => (edited = resolved)}>Edit by hand</button>
        {/if}
      </div>
      {#if edited !== null}
        <textarea class="editor" spellcheck="false" bind:value={edited}></textarea>
      {:else}
        <div class="preview">
          {#each preview as l, k (k)}
            {#if 'unresolved' in l}
              <button class="unresolved" onclick={() => reveal(l.unresolved)}>Conflict {l.unresolved + 1}: check the lines to keep above</button>
            {:else}
              <div class="rline {l.side ?? ''}">{show(l.text)}</div>
            {/if}
          {/each}
        </div>
      {/if}
      <div class="footer">
        <button class="btn" onclick={() => void getCurrentWindow().close()}>Cancel</button>
        <button class="btn primary" disabled={result === null || saving} onclick={save}>{saving ? 'Saving…' : 'Save and Mark Resolved'}</button>
      </div>
    </div>
  </div>
{:else if !error}
  <p class="message">Reading the file…</p>
{/if}

<style>
  .bar {
    flex: none;
    display: flex;
    align-items: center;
    gap: 8px;
    height: 40px;
    padding: 0 14px;
    border-bottom: 1px solid var(--border);
    color: var(--fg-muted);
  }
  .path {
    color: var(--fg);
    font-weight: 600;
    margin-right: 6px;
  }
  .left {
    margin: 0 6px 0 auto;
    font-size: 12px;
    color: var(--warning);
  }
  .left.done {
    color: var(--success);
  }
  .icon {
    display: flex;
    padding: 3px;
    color: var(--fg-muted);
    background: none;
    border: none;
    border-radius: 4px;
  }
  .icon:hover {
    color: var(--fg);
    background: var(--bg-hover);
  }
  .body {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: minmax(0, 3fr) minmax(180px, 2fr);
  }
  .panes {
    position: relative;
    overflow: auto;
    font: 12px/20px var(--font-mono);
  }
  /* Two equal halves whatever the line lengths (plain 1fr would grow to the longest line). */
  .heads,
  .pair,
  .chunk-head {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
  }
  .heads {
    position: sticky;
    top: 0;
    z-index: 1;
    font: 600 12px/28px var(--font-ui);
    background: var(--bg-elevated);
    border-bottom: 1px solid var(--border);
  }
  .head {
    padding: 0 12px;
  }
  .head.ours,
  .side-head.ours {
    color: var(--merge-ours, #2563eb);
  }
  .head.theirs,
  .side-head.theirs {
    color: var(--merge-theirs, #16a34a);
  }
  .head + .head,
  .cell + .cell,
  .side-head + .side-head {
    border-left: 1px solid var(--border);
  }
  .cell {
    min-width: 0;
    padding: 0 10px 0 34px;
    white-space: pre;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .same {
    color: var(--fg-muted);
  }
  .gap {
    padding: 0 12px;
    font: 11.5px/22px var(--font-ui);
    color: var(--fg-faint);
    background: var(--bg-sidebar);
    border-block: 1px solid var(--border);
  }
  .chunk {
    margin: 6px 0;
    border-block: 1px solid var(--warning);
  }
  .chunk.done {
    border-color: var(--success);
  }
  .chunk-head {
    font: 12px/26px var(--font-ui);
    background: var(--bg-sidebar);
    border-bottom: 1px solid var(--border);
  }
  .side-head {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    padding: 0 10px;
    white-space: nowrap;
  }
  .chunk-actions {
    display: flex;
    gap: 4px;
    margin-left: auto;
  }
  .mini {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 0 6px;
    font: 11.5px/20px var(--font-ui);
    color: var(--fg-muted);
    background: none;
    border: 1px solid var(--border);
    border-radius: 4px;
  }
  .mini.on {
    color: #fff;
    background: var(--accent);
    border-color: var(--accent);
  }
  .line {
    position: relative;
    display: block;
    padding-left: 34px;
    cursor: pointer;
    opacity: 0.6;
  }
  .line input {
    position: absolute;
    left: 10px;
    top: 3px;
    margin: 0;
  }
  .line.kept {
    opacity: 1;
  }
  .line.ours {
    background: var(--merge-ours-bg, rgba(37, 99, 235, 0.07));
  }
  .line.theirs {
    background: var(--merge-theirs-bg, rgba(22, 163, 74, 0.07));
  }
  .line.ours.kept {
    background: var(--merge-ours-kept, rgba(37, 99, 235, 0.18));
  }
  .line.theirs.kept {
    background: var(--merge-theirs-kept, rgba(22, 163, 74, 0.18));
  }
  .line:hover {
    opacity: 1;
  }
  .filler {
    background: repeating-linear-gradient(135deg, transparent 0 6px, var(--bg-hover) 6px 7px);
    font: italic 11.5px/20px var(--font-ui);
    color: var(--fg-faint);
  }
  .result {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    border-top: 2px solid var(--border);
  }
  .result-head {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 12px;
  }
  .title {
    font-weight: 600;
  }
  .muted {
    font-size: 12px;
    color: var(--fg-muted);
  }
  .link {
    padding: 0;
    font: inherit;
    font-size: 12px;
    color: var(--accent);
    background: none;
    border: none;
  }
  .preview {
    flex: 1;
    min-height: 0;
    overflow: auto;
    margin: 0 12px;
    font: 12px/20px var(--font-mono);
    border: 1px solid var(--border);
    border-radius: 6px;
  }
  .rline {
    padding: 0 10px;
    white-space: pre;
    color: var(--fg-muted);
  }
  .rline.ours {
    color: var(--fg);
    background: var(--merge-ours-kept, rgba(37, 99, 235, 0.14));
    box-shadow: inset 3px 0 0 var(--merge-ours, #2563eb);
  }
  .rline.theirs {
    color: var(--fg);
    background: var(--merge-theirs-kept, rgba(22, 163, 74, 0.14));
    box-shadow: inset 3px 0 0 var(--merge-theirs, #16a34a);
  }
  .unresolved {
    display: block;
    width: 100%;
    padding: 0 10px;
    font: italic 12px/22px var(--font-ui);
    color: var(--warning);
    text-align: left;
    background: rgba(217, 119, 6, 0.1);
    border: none;
    border-radius: 0;
  }
  .editor {
    flex: 1;
    min-height: 0;
    margin: 0 12px;
    resize: none;
    font: 12px/20px var(--font-mono);
  }
  .footer {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    padding: 10px 12px;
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
