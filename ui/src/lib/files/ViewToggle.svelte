<script lang="ts">
  // Tree / list switch above file lists.
  import { List, ListTree } from '@lucide/svelte';

  let { mode = $bindable() }: { mode: 'tree' | 'list' } = $props();
</script>

<span class="toggle">
  <button class:on={mode === 'tree'} aria-pressed={mode === 'tree'} title="Show as tree" onclick={() => (mode = 'tree')}><ListTree size={14} /></button>
  <button class:on={mode === 'list'} aria-pressed={mode === 'list'} title="Show as list" onclick={() => (mode = 'list')}><List size={14} /></button>
</span>

<style>
  .toggle {
    display: flex;
    gap: 2px;
  }
  button {
    display: flex;
    padding: 3px;
    color: var(--fg-muted);
    background: none;
    border: none;
    border-radius: 4px;
  }
  button:hover {
    background: var(--bg-hover);
  }
  button.on {
    color: var(--accent);
  }
</style>
