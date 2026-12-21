<script lang="ts">
  // Check for Updates…: the result of a check, the new version's notes, Install and
  // Restart. Opened from the menu or the toolbar's update button.
  import { fileSize } from '../format';
  import * as ipc from '../ipc';
  import Markdown from '../ui/Markdown.svelte';
  import { updates } from '../updates.svelte';

  let dialog: HTMLDialogElement;
  let notesHtml = $state<string | null>(null);

  $effect(() => {
    if (updates.dialogOpen && !dialog.open) dialog.showModal();
    if (!updates.dialogOpen && dialog.open) dialog.close();
  });

  $effect(() => {
    const notes = updates.notes?.trim();
    notesHtml = null;
    if (notes) void ipc.markdownRender(notes, null).then((h) => (notesHtml = h)).catch(() => {});
  });

  const current = $derived(updates.info?.version ?? '');
  const busy = $derived(updates.status === 'checking' || updates.status === 'downloading');
</script>

<dialog bind:this={dialog} onclose={() => (updates.dialogOpen = false)} oncancel={(e) => busy && e.preventDefault()} aria-labelledby="update-title">
  <h2 id="update-title">
    {#if updates.status === 'available' || updates.status === 'downloading'}Headspace {updates.version} is available{:else if updates.status === 'ready'}Ready to restart{:else}Software Update{/if}
  </h2>

  {#if updates.status === 'unconfigured'}
    <p>This is a development build of Headspace {current}; it doesn't look for updates. Release builds do, once a day.</p>
  {:else if updates.status === 'checking' || updates.status === 'idle'}
    <p class="muted">Looking for a new version…</p>
  {:else if updates.status === 'none'}
    <p>Headspace {current} is the newest version.</p>
  {:else if updates.status === 'error'}
    <p class="error">{updates.error}</p>
  {:else if updates.status === 'available'}
    <p>You have {current}.{#if notesHtml !== null || updates.notes} What's new:{/if}</p>
    {#if notesHtml}<div class="notes"><Markdown html={notesHtml} /></div>{:else if updates.notes}<pre class="notes">{updates.notes}</pre>{/if}
  {:else if updates.status === 'downloading'}
    <p class="muted">
      Downloading{#if updates.progress?.total}
        {fileSize(updates.progress.done)} of {fileSize(updates.progress.total)}{:else if updates.progress}
        {fileSize(updates.progress.done)}{/if}…
    </p>
    <progress max={updates.progress?.total ?? undefined} value={updates.progress?.total ? updates.progress.done : undefined}></progress>
  {:else if updates.status === 'ready'}
    <p>Headspace {updates.version} is installed. Restart to use it; your open tabs come back.</p>
  {/if}

  <div class="buttons">
    {#if updates.status === 'available'}
      <button class="btn" onclick={() => (updates.dialogOpen = false)}>Later</button>
      <button class="btn primary" onclick={() => void updates.install()}>Install and Restart</button>
    {:else if updates.status === 'ready'}
      <button class="btn" onclick={() => (updates.dialogOpen = false)}>Later</button>
      <button class="btn primary" onclick={() => updates.restart()}>Restart Now</button>
    {:else if updates.status === 'error'}
      <button class="btn" onclick={() => (updates.dialogOpen = false)}>Close</button>
      <button class="btn primary" onclick={() => void updates.check()}>Try Again</button>
    {:else}
      <button class="btn primary" disabled={busy} onclick={() => (updates.dialogOpen = false)}>OK</button>
    {/if}
  </div>
</dialog>

<style>
  dialog {
    width: min(480px, calc(100vw - 60px));
    padding: 18px 20px 16px;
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
    margin: 0 0 10px;
    font-size: 15px;
  }
  p {
    margin: 0 0 10px;
  }
  .notes {
    max-height: 260px;
    overflow: auto;
    margin: 0 0 10px;
    padding: 10px 12px;
    font-size: 12.5px;
    background: var(--bg);
    border: 1px solid var(--border);
    border-radius: 6px;
    white-space: normal;
  }
  pre.notes {
    white-space: pre-wrap;
    font: inherit;
  }
  progress {
    width: 100%;
    accent-color: var(--accent);
  }
  .muted {
    color: var(--fg-muted);
  }
  .error {
    color: var(--danger);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .buttons {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 14px;
  }
</style>
