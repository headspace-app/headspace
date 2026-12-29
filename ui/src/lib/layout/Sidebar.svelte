<script lang="ts">
  // The sidebar, as tall as the window: a header level with the toolbar (the traffic lights
  // on macOS, the app menu elsewhere, and the button that hides it), the content per tab
  // kind, and a footer.
  import type { Snippet } from 'svelte';

  let { header, children, footer, width }: { header: Snippet; children: Snippet; footer: Snippet; width: number } = $props();
</script>

<aside class="sidebar" style:width="{width}px">
  <div class="header" data-tauri-drag-region>{@render header()}</div>
  <div class="content">{@render children()}</div>
  <div class="footer">{@render footer()}</div>
</aside>

<style>
  .sidebar {
    display: flex;
    flex-direction: column;
    flex: none;
    min-width: 0;
    background: var(--bg-sidebar);
  }
  .header {
    flex: none;
    display: flex;
    align-items: center;
    gap: 4px;
    height: 52px;
    padding: 0 10px;
  }
  .content {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 6px 10px 12px;
  }
  .footer {
    flex: none;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 8px 10px;
  }
</style>
