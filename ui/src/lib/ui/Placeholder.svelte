<script lang="ts">
  // An empty state: an icon, a title, why, and optionally what to do (children).
  import type { Component, Snippet } from 'svelte';

  let { icon, title, text, children }: { icon: Component; title: string; text: string; children?: Snippet } = $props();
  const Icon = $derived(icon);
</script>

<div class="placeholder">
  <div class="icon"><Icon size={28} strokeWidth={1.5} /></div>
  <h2>{title}</h2>
  <p>{text}</p>
  {#if children}<div class="action">{@render children()}</div>{/if}
</div>

<style>
  .action {
    margin-top: 8px;
  }
  .placeholder {
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 6px;
    padding: 24px;
    text-align: center;
    color: var(--fg-muted);
  }
  .icon {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 56px;
    height: 56px;
    margin-bottom: 8px;
    color: var(--fg-muted);
    background: var(--bg-chip);
    border: 1px solid var(--border);
    border-radius: 14px;
  }
  h2 {
    margin: 0;
    font-size: 15px;
    font-weight: 600;
    color: var(--fg);
  }
  p {
    margin: 0;
    max-width: 360px;
    font-size: 12.5px;
    line-height: 1.5;
  }
</style>
