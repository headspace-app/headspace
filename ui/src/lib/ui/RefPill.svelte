<script lang="ts">
  // A branch, remote branch or tag label, the same in the commit list and details. A quiet
  // chip whose mark has the ref's color: the current branch (and a detached HEAD) blue, other
  // branches purple, remote branches orange, tags yellow.
  import { Check, Tag } from '@lucide/svelte';
  import type { RefLabel } from '../ipc';

  let { label }: { label: RefLabel } = $props();
</script>

<span class="pill {label.kind}" class:current={label.current} title={label.name}>
  {#if label.current}<Check size={11} strokeWidth={3} />{:else if label.kind === 'tag'}<Tag size={11} />{:else}<span class="dot"></span>{/if}
  <span class="name">{label.name}</span>
</span>

<style>
  .pill {
    --c: var(--ref-other);
    flex: none;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    max-width: 220px;
    height: 18px;
    padding: 0 7px;
    font-size: 11px;
    font-weight: 500;
    color: var(--fg);
    background: var(--bg-pill);
    border-radius: 5px;
    box-sizing: border-box;
  }
  .pill :global(svg) {
    flex: none;
    color: var(--c);
  }
  .dot {
    flex: none;
    width: 6px;
    height: 6px;
    background: var(--c);
    border-radius: 50%;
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
