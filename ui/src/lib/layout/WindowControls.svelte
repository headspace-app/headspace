<script lang="ts">
  // Minimize, maximize and close for the frameless window on Windows and Linux (macOS draws
  // its traffic lights over the tab bar).
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { onMount } from 'svelte';
  import { isWindows } from '../platform';

  const win = getCurrentWindow();
  let maximized = $state(false);

  onMount(() => {
    const update = () => void win.isMaximized().then((m) => (maximized = m));
    update();
    const unlisten = win.onResized(update);
    return () => void unlisten.then((f) => f());
  });
</script>

<div class="controls" class:windows={isWindows}>
  <button title="Minimize" aria-label="Minimize" onclick={() => void win.minimize()}>
    <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true"><path d="M0 5.5h10" /></svg>
  </button>
  <button
    title={maximized ? 'Restore' : 'Maximize'}
    aria-label={maximized ? 'Restore' : 'Maximize'}
    onclick={() => void win.toggleMaximize()}
  >
    {#if maximized}
      <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
        <path d="M2.5 2.5V0.5h7v7h-2" /><rect x="0.5" y="2.5" width="7" height="7" />
      </svg>
    {:else}
      <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true"><rect x="0.5" y="0.5" width="9" height="9" /></svg>
    {/if}
  </button>
  <!-- Closing the main window quits (diff windows close with it). -->
  <button class="close" title="Close" aria-label="Close" onclick={() => void win.close()}>
    <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true"><path d="M0 0l10 10M10 0L0 10" /></svg>
  </button>
</div>

<style>
  .controls {
    display: flex;
    align-self: stretch;
    flex: none;
  }
  button {
    display: grid;
    place-items: center;
    width: 46px;
    height: 100%;
    padding: 0;
    border: 0;
    border-radius: 0;
    background: none;
    color: var(--fg);
    cursor: default;
  }
  button:hover {
    background: var(--bg-hover);
  }
  button:active {
    background: var(--bg-active);
  }
  /* Windows: the red close button. Linux: round buttons like GTK's. */
  .windows button.close:hover {
    background: #c42b1c;
    color: #fff;
  }
  .windows button.close:active {
    background: #b22a1b;
    color: #fff;
  }
  .controls:not(.windows) {
    gap: 6px;
    padding: 0 10px 0 6px;
    align-items: center;
  }
  .controls:not(.windows) button {
    width: 24px;
    height: 24px;
    border-radius: 50%;
    background: var(--bg-hover);
  }
  .controls:not(.windows) button:hover {
    background: var(--bg-active);
  }
  svg {
    fill: none;
    stroke: currentColor;
    stroke-width: 1;
    shape-rendering: crispEdges;
  }
  .controls:not(.windows) svg {
    width: 8px;
    height: 8px;
    stroke-width: 1.4;
    shape-rendering: auto;
  }
</style>
