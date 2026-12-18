<script lang="ts">
  // An empty state for views that arrive in a later build.
  import type { Component } from 'svelte';

  let { icon, title, text }: { icon: Component; title: string; text: string } = $props();
  const Icon = $derived(icon);
</script>

<div class="placeholder">
  <div class="icon"><Icon size={28} strokeWidth={1.5} /></div>
  <h2>{title}</h2>
  <p>{text}</p>
</div>

<style>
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
