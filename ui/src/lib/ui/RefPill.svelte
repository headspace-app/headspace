<script lang="ts">
  // A branch, remote branch or tag label in the commit list and details.
  import { Check, Globe, Tag } from '@lucide/svelte';
  import type { RefLabel } from '../ipc';

  let { label, selected = false }: { label: RefLabel; selected?: boolean } = $props();
</script>

<span class="pill {label.kind}" class:current={label.current} class:selected>
  {#if label.current}<Check size={11} strokeWidth={3} />{:else if label.kind === 'remote'}<Globe
      size={11}
    />{:else if label.kind === 'tag'}<Tag size={11} />{/if}
  <span class="name">{label.name}</span>
</span>

<style>
  .pill {
    flex: none;
    display: inline-flex;
    align-items: center;
    gap: 3px;
    max-width: 220px;
    height: 18px;
    padding: 0 6px;
    font-size: 11.5px;
    color: var(--fg);
    background: var(--bg);
    border: 1px solid var(--border-strong);
    border-radius: 4px;
  }
  .name {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .current :global(svg) {
    color: var(--status-deleted);
  }
  .tag {
    background: color-mix(in srgb, var(--status-modified) 18%, var(--bg));
  }
  .head {
    background: color-mix(in srgb, var(--status-conflict) 22%, var(--bg));
  }
  .selected {
    color: var(--fg);
    border-color: transparent;
  }
</style>
