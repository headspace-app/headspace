<script lang="ts">
  // A file's content at a commit: text with line numbers, an image, or a note.
  import { fileSize } from '../format';
  import * as ipc from '../ipc';
  import type { Blob as GitBlob } from '../ipc';

  let { repoId, oid, path }: { repoId: number; oid: string; path: string } = $props();

  let blob = $state<GitBlob | null>(null);
  let imageUrl = $state<string | null>(null);
  let error = $state<string | null>(null);

  $effect(() => {
    let stale = false;
    let url: string | null = null;
    blob = null;
    imageUrl = null;
    error = null;
    ipc
      .repoBlob(repoId, oid, path)
      .then(async (b) => {
        if (stale) return;
        blob = b;
        if (b.content.kind === 'image') {
          const bytes = await ipc.repoBlobBytes(repoId, oid, path, 'new');
          const type = path.toLowerCase().endsWith('.svg') ? 'image/svg+xml' : '';
          url = URL.createObjectURL(new Blob([bytes], type ? { type } : {}));
          if (!stale) imageUrl = url;
        }
      })
      .catch((e) => !stale && (error = String(e)));
    return () => {
      stale = true;
      if (url) URL.revokeObjectURL(url);
    };
  });

  const lines = $derived(blob?.content.kind === 'text' ? blob.content.text.replace(/\n$/, '').split('\n') : []);
</script>

<div class="blob">
  <header>{path}{#if blob}<span class="muted"> · {fileSize(blob.size)}</span>{/if}</header>
  <div class="content">
    {#if error}
      <p class="note error">{error}</p>
    {:else if !blob}
      <p class="note">Loading…</p>
    {:else if blob.content.kind === 'text'}
      <div class="code" style:--digits={String(lines.length).length}>
        {#each lines as l, i (i)}<div class="ln"><span class="no">{i + 1}</span><span class="text">{l}</span></div>{/each}
      </div>
    {:else if blob.content.kind === 'image'}
      {#if imageUrl}<div class="image"><img src={imageUrl} alt={path} /></div>{/if}
    {:else if blob.content.kind === 'binary'}
      <p class="note">Binary file ({fileSize(blob.size)}).</p>
    {:else}
      <p class="note">This file is too large to show ({fileSize(blob.size)}).</p>
    {/if}
  </div>
</div>

<style>
  .blob {
    height: 100%;
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  header {
    flex: none;
    height: 30px;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 0 12px;
    color: var(--fg-muted);
    border-bottom: 1px solid var(--border);
    white-space: nowrap;
    overflow: hidden;
  }
  .muted {
    color: var(--fg-faint);
  }
  .content {
    flex: 1;
    overflow: auto;
  }
  .code {
    min-width: fit-content;
    font: 12px/20px var(--font-mono);
    user-select: text;
    -webkit-user-select: text;
  }
  .ln {
    display: flex;
  }
  .no {
    flex: none;
    width: calc(var(--digits) * 1ch + 16px);
    padding-right: 8px;
    text-align: right;
    color: var(--fg-faint);
    border-right: 1px solid var(--border);
    user-select: none;
    -webkit-user-select: none;
  }
  .text {
    padding: 0 12px 0 8px;
    white-space: pre;
    tab-size: 4;
  }
  .image {
    padding: 24px;
    display: flex;
    justify-content: center;
  }
  .image img {
    max-width: 100%;
    background:
      repeating-conic-gradient(var(--checker) 0% 25%, transparent 0% 50%) 0 0 / 16px 16px,
      var(--bg);
  }
  .note {
    margin: 24px;
    text-align: center;
    color: var(--fg-muted);
  }
  .error {
    color: var(--danger);
  }
</style>
