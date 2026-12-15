<script lang="ts">
  // Full-height sidebar; the macOS traffic lights sit over its top. Content is per tab kind.
  import type { Snippet } from 'svelte';

  let { children, width }: { children: Snippet; width: number } = $props();
</script>

<aside class="sidebar" style:width="{width}px">
  <div class="titlebar" data-tauri-drag-region></div>
  <div class="content">{@render children()}</div>
</aside>

<style>
  .sidebar {
    display: flex;
    flex-direction: column;
    flex: none;
    min-width: 0;
    background: var(--bg-sidebar);
  }
  .titlebar {
    height: 52px;
    flex: none;
  }
  .content {
    flex: 1;
    overflow-y: auto;
    padding: 0 8px 12px;
  }
</style>
