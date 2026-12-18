<script lang="ts">
  // The sidebar under the toolbar. Content is per tab kind.
  import type { Snippet } from 'svelte';

  let { children, width }: { children: Snippet; width: number } = $props();
</script>

<aside class="sidebar" style:width="{width}px">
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
  .content {
    flex: 1;
    overflow-y: auto;
    padding: 6px 8px 12px;
  }
</style>
