<script lang="ts">
  // A branch, remote branch or tag label in the commit list and details. The current branch
  // (and a detached HEAD) is blue, other branches purple, remote branches orange, tags yellow.
  import { Check, Tag } from '@lucide/svelte';
  import type { RefLabel } from '../ipc';

  let { label, selected = false }: { label: RefLabel; selected?: boolean } = $props();
</script>

<span class="pill {label.kind}" class:current={label.current} class:selected>
  {#if label.current}<Check size={11} strokeWidth={3} />{:else if label.kind === 'tag'}<Tag size={11} />{/if}
  <span class="name">{label.name}</span>
</span>

<style>
  .pill {
    --c: var(--ref-other);
    flex: none;
    display: inline-flex;
    align-items: center;
    gap: 3px;
    max-width: 220px;
    height: 18px;
    padding: 0 6px;
    font-size: 11.5px;
    color: color-mix(in srgb, var(--c) 80%, var(--fg));
    background: color-mix(in srgb, var(--c) 16%, transparent);
    border: 1px solid color-mix(in srgb, var(--c) 45%, transparent);
    border-radius: 4px;
    box-sizing: border-box;
  }
  .branch {
    --c: var(--ref-other);
  }
  .remote {
    --c: var(--ref-remote);
  }
  .tag {
    --c: var(--ref-tag);
  }
  .head,
  .current {
    --c: var(--ref-branch);
  }
  .name {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
</style>
