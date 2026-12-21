<script lang="ts">
  // Old and new versions of an image, with sizes: side by side, or on top of each other with
  // a divider to drag (swipe) or the new one faded in over the old (onion skin).
  import { fileSize } from '../format';
  import { diffPrefs, saveDiffPrefs, type ImageMode } from './prefs.svelte';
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
  /** Swipe divider and onion-skin opacity of the new image, 0–1. */
  let amount = $state(0.5);
  let stage = $state<HTMLDivElement>();

  const both = $derived(file.status !== 'added' && file.status !== 'untracked' && file.status !== 'deleted');
  const mode = $derived<ImageMode>(both ? diffPrefs.imageMode : 'side');
  const MODES: { value: ImageMode; label: string }[] = [
    { value: 'side', label: 'Side by Side' },
    { value: 'swipe', label: 'Swipe' },
    { value: 'onion', label: 'Onion Skin' },
  ];

  function setMode(m: ImageMode) {
    diffPrefs.imageMode = m;
    saveDiffPrefs();
    amount = 0.5;
  }

  /** Both images drawn at the same size: the larger of the two. */
  const box = $derived.by(() => {
    if (!old || !next) return null;
    const w = Math.max(old.width, next.width) || 1;
    const h = Math.max(old.height, next.height) || 1;
    return { w, h };
  });

  function swipeFrom(e: PointerEvent) {
    if (!stage) return;
    const r = stage.getBoundingClientRect();
    amount = Math.min(1, Math.max(0, (e.clientX - r.left) / r.width));
  }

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

{#if both}
  <div class="modes" role="radiogroup" aria-label="Compare images">
    {#each MODES as m (m.value)}
      <button role="radio" aria-checked={mode === m.value} class:on={mode === m.value} onclick={() => setMode(m.value)}>{m.label}</button>
    {/each}
  </div>
{/if}

{#if error}
  <p class="error">{error}</p>
{:else if mode === 'side'}
  <div class="images">
    {#if file.status !== 'added' && file.status !== 'untracked'}{@render pane('Old', 'old', old, 'Loading…')}{/if}
    {#if file.status !== 'deleted'}{@render pane('New', 'new', next, 'Loading…')}{/if}
  </div>
{:else if old && next && box}
  <div class="overlay">
    <div class="frame">
      <div
        class="stage"
        class:swipe={mode === 'swipe'}
        bind:this={stage}
        style:aspect-ratio="{box.w} / {box.h}"
        style:width="min({box.w}px, 100%)"
        role="presentation"
        onpointerdown={(e) => {
          if (mode !== 'swipe') return;
          (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
          swipeFrom(e);
        }}
        onpointermove={(e) => mode === 'swipe' && e.buttons === 1 && swipeFrom(e)}
      >
        <img src={old.url} alt="Old" />
        {#if mode === 'swipe'}
          <img src={next.url} alt="New" style:clip-path="inset(0 0 0 {amount * 100}%)" />
          <div class="divider" style:left="{amount * 100}%"><span></span></div>
        {:else}
          <img src={next.url} alt="New" style:opacity={amount} />
        {/if}
      </div>
    </div>
    <div class="controls">
      <span class="old">Old</span>
      <input type="range" min="0" max="1" step="0.01" bind:value={amount} aria-label={mode === 'swipe' ? 'Divider position' : 'New image opacity'} />
      <span class="new">New</span>
    </div>
    <div class="meta">
      Old: {#if old.width}{old.width} × {old.height}px, {/if}{fileSize(old.bytes)} · New: {#if next.width}{next.width} × {next.height}px, {/if}{fileSize(next.bytes)}
    </div>
  </div>
{:else}
  <p class="loading">Loading…</p>
{/if}

<style>
  .modes {
    display: flex;
    justify-content: center;
    gap: 2px;
    margin: 16px auto 0;
    padding: 2px;
    width: fit-content;
    background: var(--bg-hover);
    border-radius: 7px;
  }
  .modes button {
    padding: 3px 12px;
    font: inherit;
    font-size: 12px;
    color: var(--fg-muted);
    background: none;
    border: none;
    border-radius: 5px;
  }
  .modes button.on {
    color: var(--fg);
    background: var(--bg-elevated);
    box-shadow: 0 1px 2px rgba(0, 0, 0, 0.15);
  }
  .overlay {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 12px;
    padding: 20px 24px;
  }
  .overlay .frame {
    max-width: min(840px, 100%);
    box-sizing: border-box;
  }
  .stage {
    position: relative;
    max-height: 480px;
    max-width: 100%;
    background:
      repeating-conic-gradient(var(--checker) 0% 25%, transparent 0% 50%) 0 0 / 16px 16px,
      var(--bg);
  }
  .stage.swipe {
    cursor: ew-resize;
    touch-action: none;
  }
  .stage img {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: contain;
    user-select: none;
    -webkit-user-drag: none;
    pointer-events: none;
  }
  .divider {
    position: absolute;
    top: 0;
    bottom: 0;
    width: 2px;
    margin-left: -1px;
    background: var(--accent);
    pointer-events: none;
  }
  .divider span {
    position: absolute;
    top: 50%;
    left: 50%;
    width: 12px;
    height: 28px;
    background: var(--accent);
    border-radius: 6px;
    transform: translate(-50%, -50%);
  }
  .controls {
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 12px;
  }
  .controls input {
    width: 240px;
  }
  .loading {
    padding: 24px;
    text-align: center;
    color: var(--fg-muted);
  }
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
