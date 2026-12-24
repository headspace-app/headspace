<script lang="ts">
  // A branch, remote branch or tag label, the same in the commit list and details. The
  // current branch (and a detached HEAD) is blue, other branches purple, remote branches
  // orange, tags yellow.
  import { Check, Tag } from '@lucide/svelte';
  import type { RefLabel } from '../ipc';

  let { label }: { label: RefLabel } = $props();
</script>

<span class="pill {label.kind}" class:current={label.current} title={label.name}>
  {#if label.current}<Check size={11} strokeWidth={3} />{:else if label.kind === 'tag'}<Tag size={11} />{/if}
  <span class="name">{label.name}</span>
</span>

<style>
  /* The tint and outline are layers of the ref's own color at low opacity (not
     color-mix(), which some system webviews leave out when given variables). */
  .pill {
    --c: var(--ref-other);
    position: relative;
    isolation: isolate;
    flex: none;
    display: inline-flex;
    align-items: center;
    gap: 3px;
    max-width: 220px;
    height: 18px;
    padding: 0 6px;
    font-size: 11.5px;
    color: var(--c);
    border-radius: 4px;
    box-sizing: border-box;
  }
  .pill::before,
  .pill::after {
    content: '';
    position: absolute;
    inset: 0;
    z-index: -1;
    border-radius: inherit;
    pointer-events: none;
  }
  .pill::before {
    background: var(--c);
    opacity: 0.16;
  }
  .pill::after {
    border: 1px solid var(--c);
    opacity: 0.45;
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
