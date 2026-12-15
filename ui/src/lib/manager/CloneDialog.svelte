<script lang="ts">
  // Clone a repository with the user's git (credential helpers and SSH keys apply), then
  // open it.
  import { homeDir } from '@tauri-apps/api/path';
  import { open } from '@tauri-apps/plugin-dialog';
  import * as ipc from '../ipc';
  import { workspace } from '../workspace.svelte';

  const PARENT_KEY = 'headspace.cloneParent';

  let { open: visible = $bindable(false) }: { open: boolean } = $props();
  let dialog: HTMLDialogElement;
  let url = $state('');
  let parent = $state('');
  let name = $state('');
  let nameEdited = $state(false);
  let progress = $state('');
  let error = $state<string | null>(null);
  let busy = $state(false);

  $effect(() => {
    if (visible && !dialog.open) {
      error = null;
      progress = '';
      dialog.showModal();
      if (!parent) {
        const saved = localStorage.getItem(PARENT_KEY);
        if (saved) parent = saved;
        else void homeDir().then((h) => (parent = parent || h));
      }
    }
    if (!visible && dialog.open) dialog.close();
  });

  // Follow the URL until the user types their own name.
  $effect(() => {
    const u = url;
    if (nameEdited) return;
    if (!u.trim()) {
      name = '';
      return;
    }
    void ipc.cloneDefaultName(u).then((n) => !nameEdited && (name = n));
  });

  async function choose() {
    const dir = await open({ directory: true, multiple: false, title: 'Clone Into', defaultPath: parent || undefined });
    if (typeof dir === 'string') parent = dir;
  }

  async function clone(e: SubmitEvent) {
    e.preventDefault();
    busy = true;
    error = null;
    progress = 'Starting…';
    try {
      const path = await ipc.repoClone(url, parent, name, (line) => (progress = line));
      localStorage.setItem(PARENT_KEY, parent);
      visible = false;
      url = '';
      nameEdited = false;
      await workspace.openRepository(path);
    } catch (err) {
      error = String(err);
    } finally {
      busy = false;
    }
  }
</script>

<dialog bind:this={dialog} onclose={() => (visible = false)} oncancel={(e) => busy && e.preventDefault()}>
  <form onsubmit={clone}>
    <h2>Clone Repository</h2>
    <label>
      Repository URL
      <!-- svelte-ignore a11y_autofocus -->
      <input type="text" placeholder="https://github.com/owner/repo.git or git@host:owner/repo.git" bind:value={url} autofocus required disabled={busy} />
    </label>
    <label>
      Parent folder
      <span class="row">
        <input type="text" bind:value={parent} required disabled={busy} />
        <button type="button" class="btn" onclick={choose} disabled={busy}>Choose…</button>
      </span>
    </label>
    <label>
      Name
      <input type="text" bind:value={name} oninput={() => (nameEdited = true)} required disabled={busy} />
    </label>
    {#if busy || progress}<p class="progress" title={progress}>{progress}</p>{/if}
    {#if error}<p class="error">{error}</p>{/if}
    <div class="footer">
      <button type="button" class="btn" onclick={() => (visible = false)} disabled={busy}>Cancel</button>
      <button type="submit" class="btn primary" disabled={busy || !url.trim() || !parent.trim() || !name.trim()}>
        {busy ? 'Cloning…' : 'Clone'}
      </button>
    </div>
  </form>
</dialog>

<style>
  dialog {
    width: 520px;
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
  label {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin-bottom: 12px;
    color: var(--fg-muted);
  }
  input {
    width: 100%;
  }
  .row {
    display: flex;
    gap: 6px;
  }
  .progress {
    margin: 0 0 8px;
    font: 12px var(--font-mono);
    color: var(--fg-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .error {
    margin: 0 0 8px;
    color: var(--danger);
    white-space: pre-wrap;
    user-select: text;
    -webkit-user-select: text;
  }
  .footer {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 8px;
  }
</style>
