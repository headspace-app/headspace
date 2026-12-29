<script lang="ts">
  // The top row of a tool window: the file's name and folder (as over a diff), then the
  // tool's own words and buttons.
  import type { Snippet } from 'svelte';
  import { baseName, dirName } from '../format';

  let { path, start, children }: { path: string; start?: Snippet; children?: Snippet } = $props();
</script>

<header class="bar">
  {@render start?.()}
  <span class="path" title={path}>
    <span class="name">{baseName(path)}</span>
    <span class="dir">{dirName(path)}</span>
  </span>
  {@render children?.()}
</header>

<style>
  .bar {
    flex: none;
    display: flex;
    align-items: center;
    gap: 8px;
    height: 46px;
    padding: 0 12px 0 18px;
    font-size: 12px;
    color: var(--fg-muted);
    border-bottom: 1px solid var(--border);
    box-sizing: border-box;
    white-space: nowrap;
  }
  .path {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: baseline;
    gap: 8px;
  }
  .name,
  .dir {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .name {
    flex: 0 1 auto;
    min-width: 60px;
    font-size: 13px;
    font-weight: 600;
    color: var(--fg);
  }
  .dir {
    flex: 0 100 auto;
    min-width: 0;
  }
</style>
