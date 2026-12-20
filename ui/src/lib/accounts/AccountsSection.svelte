<script lang="ts">
  // The Accounts part of Preferences: who is signed in where, Sign In, and Remove.
  import { CircleUserRound, LogOut, Plus } from '@lucide/svelte';
  import { confirmAction } from '../ui/confirm';
  import { accounts } from './accounts.svelte';

  let error = $state<string | null>(null);

  $effect(() => {
    if (!accounts.loaded) void accounts.refresh().catch((e) => (error = String(e)));
  });

  async function remove(id: string, label: string) {
    if (!(await confirmAction(`Sign out of ${label}? Its token is deleted from this computer.`, 'Sign Out'))) return;
    error = null;
    await accounts.remove(id).catch((e) => (error = String(e)));
  }
</script>

<div class="accounts">
  {#each accounts.list as a (a.id)}
    <div class="account">
      <CircleUserRound size={16} strokeWidth={1.6} />
      <div class="who">
        <span class="login">{a.name ?? a.login}</span>
        <span class="where">{a.name ? `${a.login} · ` : ''}{a.host}</span>
      </div>
      <button class="icon" title="Sign Out" aria-label="Sign out of {a.login} on {a.host}" onclick={() => remove(a.id, `${a.login} on ${a.host}`)}><LogOut size={14} /></button>
    </div>
  {:else}
    <p class="none">Sign in to see pull requests and create them from Headspace.</p>
  {/each}
  <button class="btn small add" onclick={() => (accounts.signIn = { host: 'github.com' })}><Plus size={13} /> Sign In to GitHub…</button>
  {#if error}<p class="error">{error}</p>{/if}
</div>

<style>
  .accounts {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .account {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 8px;
    background: var(--bg-chip);
    border: 1px solid var(--border);
    border-radius: 7px;
  }
  .who {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .login {
    font-weight: 600;
  }
  .where {
    font-size: 12px;
    color: var(--fg-muted);
  }
  .icon {
    display: flex;
    padding: 4px;
    color: var(--fg-muted);
    background: none;
    border: none;
    border-radius: 4px;
  }
  .icon:hover {
    color: var(--fg);
    background: var(--bg-hover);
  }
  .none {
    margin: 0;
    font-size: 12px;
    color: var(--fg-muted);
  }
  .add {
    align-self: flex-start;
  }
  .error {
    margin: 0;
    color: var(--danger);
  }
</style>
