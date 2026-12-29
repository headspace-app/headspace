<script lang="ts">
  // The current workspace (a named set of open tabs), at the foot of the sidebar. Clicking it
  // switches to another one, or creates, renames or deletes one.
  import { ChevronsUpDown, Layers } from '@lucide/svelte';
  import { workspaceMenu } from '../manager/workspaces';
  import { workspace } from '../workspace.svelte';

  function open(e: MouseEvent) {
    const box = (e.currentTarget as HTMLElement).getBoundingClientRect();
    workspaceMenu({ x: box.left, y: box.top - 4 });
  }
</script>

<button
  class="tool workspace"
  title="Workspace: {workspace.currentName}"
  aria-label="Workspace: {workspace.currentName}"
  aria-haspopup="menu"
  disabled={workspace.switching}
  onclick={open}><Layers size={16} strokeWidth={1.7} /><span>{workspace.currentName}</span><ChevronsUpDown size={13} /></button
>

<style>
  /* Lined up with the sidebar's items; a long name gives way to the gear beside it. */
  .workspace {
    flex: 0 1 auto;
    min-width: 0;
    gap: 9px;
    padding: 0 8px 0 10px;
  }
  span {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
</style>
