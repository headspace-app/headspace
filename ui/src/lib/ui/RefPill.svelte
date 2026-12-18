<script lang="ts">
  // A branch, remote branch or tag label in the commit list and details. The current branch
  // (and a detached HEAD) is blue, other branches purple, remote branches orange, tags yellow.
  // `solid` is the filled badge used in the commit list; otherwise a light outlined pill.
  import { Check, GitBranch, Tag } from '@lucide/svelte';
  import type { RefLabel } from '../ipc';

  let { label, selected = false, solid = false }: { label: RefLabel; selected?: boolean; solid?: boolean } = $props();
</script>

<span class="pill {label.kind}" class:current={label.current} class:selected class:solid title={label.name}>
  {#if label.current}<Check size={11} strokeWidth={3} />{:else if label.kind === 'tag'}<Tag size={11} />{:else if solid}<GitBranch
      size={11}
      strokeWidth={2.2}
    />{/if}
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
  /* Filled badge: dark text on the light orange/yellow, white on the rest. */
  .solid {
    height: 19px;
    gap: 4px;
    padding: 0 7px;
    font-weight: 600;
    color: #fff;
    background: var(--c);
    border: none;
    border-radius: 5px;
  }
  .solid.remote,
  .solid.tag {
    color: #241a00;
  }
  .name {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
</style>
