<script lang="ts">
  import { displayAccelerator, primaryModifier } from '../accelerator';
  // Commit message (subject and description), Amend, and the Commit button. The draft is kept
  // on the repository so it survives switching views and tabs.
  import { History } from '@lucide/svelte';
  import * as ipc from '../ipc';
  import type { RepoTab } from '../repo/repo.svelte';
  import { popup } from '../ui/menu';

  /** Subjects longer than this get a counter; past 72 it turns red. */
  const SOFT = 50;
  const HARD = 72;

  let { repo }: { repo: RepoTab } = $props();

  const d = $derived(repo.draft);
  const staged = $derived(repo.status.staged.length);
  const conflicts = $derived(repo.status.unstaged.some((f) => f.status === 'conflicted'));
  const merging = $derived(repo.operation?.state === 'merge');
  /** Rebases, cherry-picks and reverts finish with Continue in the banner. */
  const continuing = $derived(!!repo.operation && !merging);
  const canCommit = $derived(
    !repo.busy && d.subject.trim().length > 0 && (staged > 0 || d.amend || merging) && !conflicts && !continuing,
  );
  const unborn = $derived(repo.info.head.unborn);

  // A merge in progress brings its prepared message, once: cleared, it stays cleared. It
  // goes away again if the merge is aborted (unless it was edited).
  $effect(() => {
    const message = merging ? repo.operation?.message : null;
    if (message && message !== d.filledFor && !d.subject && !d.body) {
      const [subject, ...rest] = message.split('\n');
      d.subject = subject ?? '';
      d.body = rest.join('\n').trim();
      d.loadedFromOperation = true;
      d.filledFor = message;
    } else if (!repo.operation) {
      if (d.loadedFromOperation) {
        d.subject = '';
        d.body = '';
        d.loadedFromOperation = false;
      }
      d.filledFor = null;
    }
  });

  async function toggleAmend(on: boolean) {
    d.amend = on;
    if (on && !d.subject && !d.body) {
      const message = await ipc.repoHeadMessage(repo.id).catch(() => '');
      // Amend turned off again, or the user started typing, while it loaded.
      if (!d.amend || d.subject || d.body) return;
      const [subject, ...rest] = message.split('\n');
      d.subject = subject ?? '';
      d.body = rest.join('\n').trim();
      d.loadedFromHead = true;
    } else if (!on && d.loadedFromHead) {
      d.subject = '';
      d.body = '';
      d.loadedFromHead = false;
    }
  }

  async function commit() {
    if (!canCommit) return;
    const message = d.body.trim() ? `${d.subject.trim()}\n\n${d.body.trim()}\n` : `${d.subject.trim()}\n`;
    if (await repo.commit(message, d.amend)) {
      d.subject = '';
      d.body = '';
      d.amend = false;
      d.loadedFromHead = false;
      d.loadedFromOperation = false;
    }
  }

  /** Put a message in the fields (from the recent messages menu). */
  function useMessage(message: string) {
    const [subject, ...rest] = message.split('\n');
    d.subject = subject ?? '';
    d.body = rest.join('\n').trim();
    d.loadedFromHead = d.loadedFromOperation = false;
  }

  async function recentMenu(e: MouseEvent) {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const messages = await ipc.repoRecentMessages(repo.id).catch(() => []);
    const short = (s: string) => (s.length > 70 ? `${s.slice(0, 69)}…` : s);
    void popup(
      messages.length
        ? messages.map((m) => ({ label: short(m.split('\n')[0]), action: () => useMessage(m) }))
        : [{ label: 'No recent commit messages', enabled: false, action: () => {} }],
      { x: r.right - 260, y: r.bottom + 4 },
    );
  }

  function keydown(e: KeyboardEvent) {
    if (e.key === 'Enter' && primaryModifier(e)) {
      e.preventDefault();
      void commit();
    }
  }

  const label = $derived(
    merging
      ? 'Commit Merge'
      : d.amend
      ? staged
        ? `Amend with ${staged} ${staged === 1 ? 'File' : 'Files'}`
        : 'Amend Message'
      : `Commit ${staged} ${staged === 1 ? 'File' : 'Files'}`,
  );
</script>

<div class="box">
  <div class="fields">
    <div class="subject-row">
      <input
        class="subject"
        type="text"
        placeholder="Commit subject"
        bind:value={d.subject}
        oninput={() => (d.loadedFromHead = d.loadedFromOperation = false)}
        onkeydown={keydown}
        aria-label="Commit subject"
      />
      {#if d.subject.length > SOFT}
        <span class="counter" class:over={d.subject.length > HARD} title="Subjects read best under {HARD} characters">{HARD - d.subject.length}</span>
      {/if}
      <button class="recent" title="Recent Commit Messages" aria-label="Recent commit messages" disabled={unborn} onclick={recentMenu}
        ><History size={14} strokeWidth={1.7} /></button
      >
    </div>
    <textarea
      class="body"
      placeholder="Description"
      rows="3"
      bind:value={d.body}
      oninput={() => (d.loadedFromHead = d.loadedFromOperation = false)}
      onkeydown={keydown}
      aria-label="Description"
    ></textarea>
  </div>
  <div class="actions">
    <label title={unborn ? 'There is no commit to amend yet' : 'Replace the last commit'}>
      <input type="checkbox" checked={d.amend} disabled={unborn || repo.busy || !!repo.operation} onchange={(e) => toggleAmend(e.currentTarget.checked)} />
      Amend
    </label>
    {#if conflicts}<span class="hint">Resolve conflicts before committing</span>
    {:else if continuing}<span class="hint">Use Continue in the banner above</span>{/if}
    <button class="btn primary" disabled={!canCommit} onclick={commit} title={displayAccelerator('CmdOrCtrl+Enter')}>{repo.busy ? 'Working…' : label}</button>
  </div>
</div>

<style>
  .box {
    flex: none;
    padding: 10px 12px 12px;
  }
  .fields {
    border: 1px solid var(--border-strong);
    border-radius: 10px;
    overflow: hidden;
  }
  .fields:focus-within {
    border-color: var(--accent);
  }
  .subject-row {
    display: flex;
    align-items: center;
  }
  .subject,
  .body {
    width: 100%;
    border: none;
    border-radius: 0;
    box-shadow: none !important;
    background: transparent;
  }
  .subject {
    height: 36px;
    padding: 0 12px;
    font-weight: 500;
  }
  .body {
    display: block;
    resize: vertical;
    min-height: 64px;
    padding: 2px 12px 10px;
    font-family: inherit;
  }
  .recent {
    flex: none;
    display: flex;
    margin-right: 4px;
    padding: 3px;
    color: var(--fg-muted);
    background: none;
    border: none;
    border-radius: 5px;
  }
  .recent:hover:not(:disabled) {
    color: var(--fg);
    background: var(--bg-hover);
  }
  .recent:disabled {
    opacity: 0.4;
  }
  .counter {
    padding: 0 8px;
    font-size: 12px;
    color: var(--fg-muted);
    font-variant-numeric: tabular-nums;
  }
  .counter.over {
    color: var(--danger);
  }
  .actions {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-top: 10px;
  }
  .actions .btn {
    height: 30px;
    padding: 0 16px;
    font-weight: 600;
    border-radius: 8px;
  }
  label {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-right: auto;
  }
  .hint {
    font-size: 12px;
    color: var(--status-conflict);
  }
</style>
