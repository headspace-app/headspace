<script lang="ts">
  // The Accounts part of Preferences: who is signed in where, Sign In, and Remove.
  import Group from '../settings/Group.svelte';
  import Row from '../settings/Row.svelte';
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

{#if error}<p role="alert">{error}</p>{/if}
<Group note="With an account, Headspace shows and creates pull requests, and signs in to its host when fetching and pushing.">
  {#each accounts.list as a (a.id)}
    <Row label={a.name ?? a.login} hint="{a.name ? `${a.login} · ` : ''}{a.host}">
      <button class="btn" aria-label="Sign out of {a.login} on {a.host}" onclick={() => remove(a.id, `${a.login} on ${a.host}`)}>Sign Out</button>
    </Row>
  {/each}
  <Row label={accounts.list.length ? 'Another account' : 'No accounts yet'} hint="GitHub, GitLab or Bitbucket">
    <button class="btn" onclick={() => (accounts.signIn = {})}>Add Account…</button>
  </Row>
</Group>

<style>
  p {
    margin: 0 2px 12px;
    color: var(--danger);
  }
</style>
