<script lang="ts">
  // Repository Manager sidebar: Services and recent repositories.
  import { ChevronDown, Clock, Cloud, X } from '@lucide/svelte';
  import { baseName } from '../format';
  import { workspace } from '../workspace.svelte';
</script>

<section>
  <h3><ChevronDown size={12} /> Services</h3>
  <div class="row disabled" title="Accounts arrive in a later build"><Cloud size={14} strokeWidth={1.6} /> Accounts</div>
</section>
<section>
  <h3><ChevronDown size={12} /> Recent</h3>
  {#each workspace.recent as path (path)}
    <div class="row recent" title={path}>
      <button class="open" onclick={() => void workspace.openRepository(path)}>
        <Clock size={14} strokeWidth={1.6} /><span>{baseName(path)}</span>
      </button>
      <button class="remove" title="Remove from Recent" onclick={() => void workspace.removeRecent(path)}><X size={12} /></button>
    </div>
  {:else}
    <div class="empty">No recent repositories</div>
  {/each}
</section>

<style>
  section {
    margin-bottom: 8px;
  }
  h3 {
    display: flex;
    align-items: center;
    gap: 4px;
    margin: 0;
    height: var(--row-height);
    font-size: 13px;
    font-weight: 600;
    color: var(--fg-muted);
  }
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
    height: var(--row-height);
    padding-left: 20px;
    border-radius: 6px;
  }
  .row.disabled {
    opacity: 0.55;
  }
  .recent {
    padding-left: 12px;
    padding-right: 4px;
  }
  .recent:hover {
    background: var(--bg-hover);
  }
  .open {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 8px;
    height: 100%;
    padding: 0 0 0 8px;
    font: inherit;
    color: var(--fg);
    text-align: left;
    background: none;
    border: none;
  }
  .open span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .remove {
    display: none;
    padding: 3px;
    color: var(--fg-muted);
    background: none;
    border: none;
    border-radius: 4px;
  }
  .recent:hover .remove {
    display: flex;
  }
  .remove:hover {
    background: var(--bg-active);
  }
  .empty {
    padding-left: 20px;
    font-size: 12px;
    color: var(--fg-faint);
  }
</style>
