<script lang="ts">
  // One setting: its name and a short explanation, with the control on the right. `id` is the
  // control's id: clicking the name then acts on it, and it can point to `{id}-hint`.
  import type { Snippet } from 'svelte';

  let { label, hint, id, children }: { label: string; hint?: string; id?: string; children?: Snippet } = $props();
</script>

<div class="row">
  <div class="text">
    {#if id}<label for={id}>{label}</label>{:else}<span>{label}</span>{/if}
    {#if hint}<span class="hint" id={id && `${id}-hint`}>{hint}</span>{/if}
  </div>
  {@render children?.()}
</div>

<style>
  .row {
    display: flex;
    align-items: center;
    gap: 16px;
    min-height: 44px;
    padding: 8px 14px;
    box-sizing: border-box;
  }
  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .hint {
    font-size: 12px;
    color: var(--fg-muted);
  }
</style>
