<script lang="ts">
  import { displayAccelerator, primaryModifier } from '../accelerator';
  // Commit message (subject and description), Amend, and the Commit button. The draft is kept
  // on the repository so it survives switching views and tabs.
  import * as ipc from '../ipc';
  import type { RepoTab } from '../repo/repo.svelte';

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

  // A merge in progress brings its prepared message; it goes away again if the merge is
  // aborted (unless it was edited).
  $effect(() => {
    const message = merging ? repo.operation?.message : null;
    if (message && !d.subject && !d.body) {
      const [subject, ...rest] = message.split('\n');
      d.subject = subject ?? '';
      d.body = rest.join('\n').trim();
      d.loadedFromOperation = true;
    } else if (!repo.operation && d.loadedFromOperation) {
      d.subject = '';
      d.body = '';
      d.loadedFromOperation = false;
    }
  });

  async function toggleAmend(on: boolean) {
    d.amend = on;
    if (on && !d.subject && !d.body) {
      const message = await ipc.repoHeadMessage(repo.id).catch(() => '');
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
    border-top: 1px solid var(--border);
    background: var(--bg);
  }
  .fields {
    border: 1px solid var(--border);
    border-radius: 6px;
    overflow: hidden;
  }
  .fields:focus-within {
    border-color: var(--accent);
  }
  .subject-row {
    display: flex;
    align-items: center;
    border-bottom: 1px solid var(--border);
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
    height: 30px;
    font-weight: 500;
  }
  .body {
    display: block;
    resize: vertical;
    min-height: 54px;
    font-family: inherit;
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
