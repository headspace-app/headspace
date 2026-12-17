<script lang="ts">
  // Save local changes as a stash.
  import type { RepoTab } from '../repo/repo.svelte';

  let { open: visible = $bindable(false), repo }: { open: boolean; repo: RepoTab | null } = $props();
  let dialog: HTMLDialogElement;
  let message = $state('');
  let includeUntracked = $state(true);
  let keepIndex = $state(false);
  let error = $state<string | null>(null);
  let busy = $state(false);

  const hasUntracked = $derived(repo?.status.unstaged.some((f) => f.status === 'untracked') ?? false);
  const nothing = $derived(!repo || (repo.status.staged.length === 0 && repo.status.unstaged.length === 0));

  $effect(() => {
    if (visible && !dialog.open) {
      error = null;
      message = '';
      dialog.showModal();
    }
    if (!visible && dialog.open) dialog.close();
  });

  async function save(e: SubmitEvent) {
    e.preventDefault();
    if (!repo) return;
    busy = true;
    error = null;
    const ok = await repo.stashSave(message, includeUntracked && hasUntracked, keepIndex);
    busy = false;
    if (ok) visible = false;
    else {
      error = repo.notice;
      repo.notice = null;
    }
  }
</script>

<dialog bind:this={dialog} onclose={() => (visible = false)} oncancel={(e) => busy && e.preventDefault()}>
  <form onsubmit={save}>
    <h2>Stash Changes</h2>
    {#if nothing}
      <p class="muted">There are no local changes to stash.</p>
    {:else}
      <label class="field">
        Message
        <!-- svelte-ignore a11y_autofocus -->
        <input type="text" placeholder="Optional" bind:value={message} autofocus disabled={busy} />
      </label>
      <label class="check" class:muted={!hasUntracked}>
        <input type="checkbox" bind:checked={includeUntracked} disabled={busy || !hasUntracked} />
        Include untracked files
      </label>
      <label class="check">
        <input type="checkbox" bind:checked={keepIndex} disabled={busy} />
        Keep staged changes
      </label>
    {/if}
    {#if error}<p class="error">{error}</p>{/if}
    <div class="footer">
      <button type="button" class="btn" onclick={() => (visible = false)} disabled={busy}>Cancel</button>
      <button type="submit" class="btn primary" disabled={busy || nothing}>{busy ? 'Stashing…' : 'Stash'}</button>
    </div>
  </form>
</dialog>

<style>
  dialog {
    width: 420px;
    padding: 20px;
    color: var(--fg);
    background: var(--bg-elevated);
    border: 1px solid var(--border);
    border-radius: 10px;
    box-shadow: 0 12px 40px rgba(0, 0, 0, 0.25);
  }
  dialog::backdrop {
    background: rgba(0, 0, 0, 0.2);
  }
  h2 {
    margin: 0 0 14px;
    font-size: 15px;
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin-bottom: 12px;
    color: var(--fg-muted);
  }
  .check {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 8px;
  }
  input[type='text'] {
    width: 100%;
  }
  .muted {
    color: var(--fg-muted);
  }
  .error {
    margin: 8px 0;
    color: var(--danger);
    white-space: pre-wrap;
    user-select: text;
    -webkit-user-select: text;
  }
  .footer {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 14px;
  }
</style>
