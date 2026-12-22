<script lang="ts">
  // Interactive rebase: the branch's commits from the chosen one up, newest at the top.
  // Reorder by dragging (or the arrows), and pick an action for each; squash and fixup meld
  // a commit into the one below it.
  import { ArrowDown, ArrowUp, GripVertical } from '@lucide/svelte';
  import { relativeTime, shortSha } from '../format';
  import * as ipc from '../ipc';
  import type { RebaseAction } from '../ipc';
  import { rebaseDialog } from './dialog.svelte';
  import { ACTIONS, initialRows, moveRow, rebaseProblem, resultSummary, toSteps, unchanged, type RebaseRow } from './rebase';

  let dialog: HTMLDialogElement;
  let rows = $state<RebaseRow[]>([]);
  let autostash = $state(true);
  let dragging = $state<number | null>(null);
  let over = $state<number | null>(null);

  const current = $derived(rebaseDialog.current);
  const problem = $derived(rebaseProblem(rows));
  const same = $derived(current ? unchanged(rows, current.plan) : true);

  $effect(() => {
    if (current) {
      rows = initialRows(current.plan);
      if (!dialog.open) dialog.showModal();
    } else if (dialog.open) {
      dialog.close();
    }
  });

  function close() {
    rebaseDialog.current = null;
  }

  function move(from: number, to: number) {
    rows = moveRow(rows, from, to);
  }

  function setAction(i: number, action: RebaseAction) {
    rows[i].action = action;
  }

  async function start() {
    if (!current || problem || same) return;
    const { repo, plan } = current;
    const steps = toSteps($state.snapshot(rows));
    close();
    await repo.run(() => ipc.repoRebaseInteractive(repo.id, plan.onto, steps, autostash), true);
    if (!repo.notice && repo.operation?.editing) repo.view = 'changes';
  }
</script>

<dialog bind:this={dialog} onclose={close} aria-labelledby="rebase-title">
  {#if current}
    <h2 id="rebase-title">Interactive Rebase of “{current.plan.branch}”</h2>
    <p class="intro">
      Newest commit at the top. Drag the handles (or use the arrows) to reorder; Squash and Fixup meld a commit into the one below it. Starting from
      {current.plan.onto ? shortSha(current.plan.onto) : 'the first commit'}.
    </p>
    <ol class="rows">
      {#each rows as row, i (row.commit.oid)}
        <!-- Dragged by the grip with pointer events: HTML drag and drop doesn't reach the page
             on Windows (the window takes it for file drops), and a draggable row would steal
             text selection in the reword box. -->
        <li class="row {row.action}" class:dragging={dragging === i} class:over={over === i && dragging !== null && dragging !== i} data-rebase-row={i}>
          <div class="line">
            <span
              class="grip"
              aria-hidden="true"
              onpointerdown={(e) => {
                if (e.button !== 0) return;
                e.preventDefault();
                e.currentTarget.setPointerCapture(e.pointerId);
                dragging = i;
                over = i;
              }}
              onpointermove={(e) => {
                if (dragging === null) return;
                const el = document.elementFromPoint(e.clientX, e.clientY)?.closest('[data-rebase-row]');
                if (el) over = Number(el.getAttribute('data-rebase-row'));
              }}
              onpointerup={() => {
                if (dragging !== null && over !== null && over !== dragging) move(dragging, over);
                dragging = over = null;
              }}
              onpointercancel={() => (dragging = over = null)}><GripVertical size={14} /></span
            >
            <select value={row.action} onchange={(e) => setAction(i, e.currentTarget.value as RebaseAction)} aria-label="Action for {row.commit.summary}">
              {#each ACTIONS as a (a.value)}<option value={a.value} title={a.hint}>{a.label}</option>{/each}
            </select>
            <span class="sha">{shortSha(row.commit.oid)}</span>
            <span class="summary" title={row.commit.message}>{row.commit.summary}</span>
            <span class="meta">{row.commit.authorName} · {relativeTime(row.commit.time)}</span>
            <button class="icon" title="Move up" aria-label="Move up" disabled={i === 0} onclick={() => move(i, i - 1)}><ArrowUp size={13} /></button>
            <button class="icon" title="Move down" aria-label="Move down" disabled={i === rows.length - 1} onclick={() => move(i, i + 1)}
              ><ArrowDown size={13} /></button
            >
          </div>
          {#if row.action === 'reword'}
            <textarea class="message" rows="3" bind:value={row.message} spellcheck="true" aria-label="New message"></textarea>
          {/if}
        </li>
      {/each}
    </ol>
    <label class="check"><input type="checkbox" bind:checked={autostash} /> Stash local changes and reapply them afterwards</label>
    <div class="footer">
      <span class="summary-line" class:error={!!problem}>{problem ?? (same ? 'Nothing changed yet.' : resultSummary(rows))}</span>
      <button class="btn" onclick={close}>Cancel</button>
      <button class="btn primary" disabled={!!problem || same || current.repo.busy} onclick={start}>Start Rebase</button>
    </div>
  {/if}
</dialog>

<style>
  dialog {
    width: min(820px, 92vw);
    max-height: 86vh;
    padding: 20px;
    color: var(--fg);
    background: var(--bg-elevated);
    border: 1px solid var(--border);
    border-radius: 10px;
    box-shadow: 0 12px 40px rgba(0, 0, 0, 0.25);
  }
  dialog[open] {
    display: flex;
    flex-direction: column;
  }
  dialog::backdrop {
    background: rgba(0, 0, 0, 0.2);
  }
  h2 {
    margin: 0 0 6px;
    font-size: 15px;
  }
  .intro {
    margin: 0 0 12px;
    color: var(--fg-muted);
    font-size: 12.5px;
  }
  .rows {
    flex: 1;
    min-height: 0;
    overflow: auto;
    margin: 0;
    padding: 0;
    list-style: none;
    border: 1px solid var(--border);
    border-radius: 6px;
  }
  .row {
    padding: 4px 8px;
    border-bottom: 1px solid var(--border);
    background: var(--bg-elevated);
  }
  .row:last-child {
    border-bottom: none;
  }
  .row.dragging {
    opacity: 0.4;
  }
  .row.over {
    box-shadow: inset 0 2px 0 var(--accent);
  }
  .row.drop .summary,
  .row.drop .sha {
    text-decoration: line-through;
    color: var(--fg-muted);
  }
  .row.squash,
  .row.fixup {
    padding-left: 28px;
  }
  .line {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }
  .grip {
    display: flex;
    color: var(--fg-faint);
    cursor: grab;
    touch-action: none;
  }
  select {
    width: 90px;
  }
  .sha {
    font-family: var(--font-mono);
    font-size: 11.5px;
    color: var(--fg-muted);
  }
  .summary {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .meta {
    flex: none;
    font-size: 12px;
    color: var(--fg-muted);
  }
  .icon {
    display: flex;
    padding: 3px;
    color: var(--fg-muted);
    background: none;
    border: none;
    border-radius: 4px;
  }
  .icon:hover:not(:disabled) {
    color: var(--fg);
    background: var(--bg-hover);
  }
  .icon:disabled {
    opacity: 0.3;
  }
  .message {
    width: 100%;
    margin: 6px 0 4px;
    box-sizing: border-box;
    font: 12.5px var(--font-mono);
    resize: vertical;
  }
  .check {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-top: 12px;
  }
  .footer {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 16px;
  }
  .summary-line {
    flex: 1;
    color: var(--fg-muted);
  }
  .summary-line.error {
    color: var(--danger);
  }
</style>
