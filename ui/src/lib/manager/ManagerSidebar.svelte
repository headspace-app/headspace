<script lang="ts">
  // Repository Manager sidebar: Services (signed-in accounts) and recent repositories.
  import { ChevronDown, CircleUserRound, Clock, Plus, X } from '@lucide/svelte';
  import { accounts } from '../accounts/accounts.svelte';
  import { baseName } from '../format';
  import { workspace } from '../workspace.svelte';

  $effect(() => {
    if (!accounts.loaded) void accounts.refresh().catch(() => {});
  });
</script>

<section>
  <h3><ChevronDown size={12} /> Services</h3>
  {#each accounts.list as a (a.id)}
    <div class="row" title="{a.login} on {a.host}"><CircleUserRound size={14} strokeWidth={1.6} /> <span class="ellipsis">{a.login}</span><span class="host">{a.host}</span></div>
  {/each}
  <button class="row action" onclick={() => (accounts.signIn = { host: 'github.com' })}><Plus size={14} strokeWidth={1.6} /> {accounts.list.length ? 'Add Account…' : 'Sign In to GitHub…'}</button>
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
  .ellipsis {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .host {
    margin-left: auto;
    padding-right: 8px;
    font-size: 11.5px;
    color: var(--fg-faint);
  }
  .action {
    width: 100%;
    font: inherit;
    color: var(--fg-muted);
    text-align: left;
    background: none;
    border: none;
  }
  .action:hover {
    color: var(--fg);
    background: var(--bg-hover);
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
