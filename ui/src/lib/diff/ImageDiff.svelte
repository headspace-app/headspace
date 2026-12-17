<script lang="ts">
  // Old and new versions of an image side by side, with sizes.
  import { fileSize } from '../format';
  import { loadBytes, type DiffFile, type DiffTarget } from './target';

  let { target, file }: { target: DiffTarget; file: DiffFile } = $props();

  interface Side {
    url: string;
    bytes: number;
    width: number;
    height: number;
  }
  let old = $state<Side | null>(null);
  let next = $state<Side | null>(null);
  let error = $state<string | null>(null);

  function mime(path: string): string {
    const ext = path.slice(path.lastIndexOf('.') + 1).toLowerCase();
    if (ext === 'svg') return 'image/svg+xml';
    if (ext === 'jpg') return 'image/jpeg';
    if (ext === 'tif') return 'image/tiff';
    return `image/${ext}`;
  }

  async function load(side: 'old' | 'new', path: string): Promise<Side> {
    const buf = await loadBytes(target, path, side);
    const url = URL.createObjectURL(new Blob([buf], { type: mime(path) }));
    const img = new Image();
    img.src = url;
    await img.decode().catch(() => {});
    return { url, bytes: buf.byteLength, width: img.naturalWidth, height: img.naturalHeight };
  }

  $effect(() => {
    void target;
    const f = file;
    let cancelled = false;
    old = next = null;
    error = null;
    const tasks: Promise<void>[] = [];
    if (f.status !== 'added' && f.status !== 'untracked') tasks.push(load('old', f.oldPath ?? f.path).then((s) => void (cancelled ? 0 : (old = s))));
    if (f.status !== 'deleted') tasks.push(load('new', f.path).then((s) => void (cancelled ? 0 : (next = s))));
    Promise.all(tasks).catch((e) => (error = String(e)));
    return () => {
      cancelled = true;
      if (old) URL.revokeObjectURL(old.url);
      if (next) URL.revokeObjectURL(next.url);
    };
  });
</script>

{#snippet pane(label: string, cls: string, side: Side | null, missing: string)}
  <figure>
    <figcaption class={cls}>{label}</figcaption>
    {#if side}
      <div class="frame"><img src={side.url} alt={label} /></div>
      <div class="meta">
        {#if side.width}W: {side.width}px | H: {side.height}px ({fileSize(side.bytes)}){:else}{fileSize(side.bytes)}{/if}
      </div>
    {:else}
      <div class="frame none">{missing}</div>
    {/if}
  </figure>
{/snippet}

<div class="images">
  {#if error}
    <p class="error">{error}</p>
  {:else}
    {#if file.status !== 'added' && file.status !== 'untracked'}{@render pane('Old', 'old', old, 'Loading…')}{/if}
    {#if file.status !== 'deleted'}{@render pane('New', 'new', next, 'Loading…')}{/if}
  {/if}
</div>

<style>
  .images {
    display: flex;
    justify-content: center;
    gap: 48px;
    padding: 24px;
  }
  figure {
    margin: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    min-width: 0;
    flex: 0 1 420px;
  }
  figcaption {
    font-size: 15px;
  }
  .old {
    color: var(--status-deleted);
  }
  .new {
    color: var(--status-added);
  }
  .frame {
    padding: 12px;
    background: var(--bg-elevated);
    border: 1px solid var(--border);
    border-radius: 4px;
    box-shadow: 0 1px 3px rgba(0, 0, 0, 0.12);
  }
  .frame img {
    display: block;
    max-width: 100%;
    max-height: 360px;
    /* Checkerboard behind transparent pixels. */
    background:
      repeating-conic-gradient(var(--checker) 0% 25%, transparent 0% 50%) 0 0 / 16px 16px,
      var(--bg);
  }
  .none {
    color: var(--fg-muted);
  }
  .meta {
    font-size: 12px;
    color: var(--fg-muted);
  }
  .error {
    color: var(--danger);
  }
</style>
