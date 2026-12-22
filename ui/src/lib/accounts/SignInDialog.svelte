<script lang="ts">
  // Sign in to a hosting service. GitHub: with the browser (a code to enter on github.com,
  // which Headspace waits on), or a personal access token (also for GitHub Enterprise).
  // GitLab (also self-managed): a personal access token. Bitbucket Cloud: an Atlassian API
  // token with the account's email. The token is checked with the service, then kept in the
  // system's password store.
  import { Copy, ExternalLink } from '@lucide/svelte';
  import { writeText } from '../clipboard';
  import { SERVICES, defaultHost, serviceName, tokenHelp } from '../hosting';
  import * as ipc from '../ipc';
  import type { DeviceCode, Service } from '../ipc';
  import { accounts } from './accounts.svelte';

  let dialog: HTMLDialogElement;
  let service = $state<Service>('github');
  let mode = $state<'browser' | 'token'>('browser');
  let host = $state('github.com');
  let token = $state('');
  let email = $state('');
  let code = $state<DeviceCode | null>(null);
  let busy = $state(false);
  let error = $state<string | null>(null);
  let copied = $state(false);

  const name = $derived(serviceName(service));
  const ownServer = $derived(host.trim().toLowerCase() !== defaultHost(service));
  const help = $derived(tokenHelp(service, host.trim() || defaultHost(service)));
  const browser = $derived(service === 'github' && accounts.browserSignIn);

  $effect(() => {
    const req = accounts.signIn;
    if (req && !dialog.open) {
      service = req.service ?? 'github';
      host = req.host ?? defaultHost(service);
      token = '';
      email = '';
      code = null;
      error = null;
      busy = false;
      mode = service === 'github' && accounts.browserSignIn && host === 'github.com' ? 'browser' : 'token';
      dialog.showModal();
    }
    if (!req && dialog.open) dialog.close();
  });

  function pick(s: Service) {
    if (busy) return;
    service = s;
    host = defaultHost(s);
    error = null;
    mode = s === 'github' && accounts.browserSignIn ? 'browser' : 'token';
  }

  function close() {
    if (code) void ipc.accountSignInCancel();
    accounts.signIn = null;
  }

  async function startBrowser() {
    error = null;
    busy = true;
    try {
      code = await ipc.accountSignInStart();
      await ipc.openUrl(code.verificationUri).catch(() => {});
      const account = await ipc.accountSignInFinish(code);
      accounts.added(account);
      code = null;
      accounts.signIn = null;
    } catch (e) {
      if (accounts.signIn) error = String(e);
      code = null;
    } finally {
      busy = false;
    }
  }

  async function addToken(e: SubmitEvent) {
    e.preventDefault();
    error = null;
    busy = true;
    try {
      accounts.added(await ipc.accountAddToken(service, host, token, service === 'bitbucket' ? email : null));
      accounts.signIn = null;
    } catch (err) {
      error = String(err);
    } finally {
      busy = false;
    }
  }

  async function copyCode() {
    if (!code) return;
    await writeText(code.userCode);
    copied = true;
    setTimeout(() => (copied = false), 1500);
  }
</script>

<dialog bind:this={dialog} onclose={close} aria-labelledby="sign-in-title">
  <h2 id="sign-in-title">Sign in to {name}</h2>

  <div class="segmented" role="tablist" aria-label="Service">
    {#each SERVICES as s (s)}
      <button role="tab" aria-selected={service === s} class:on={service === s} disabled={busy} onclick={() => pick(s)}>{serviceName(s)}</button>
    {/each}
  </div>

  {#if browser}
    <div class="segmented" role="tablist" aria-label="How">
      <button role="tab" aria-selected={mode === 'browser'} class:on={mode === 'browser'} disabled={busy} onclick={() => (mode = 'browser')}>Browser</button>
      <button role="tab" aria-selected={mode === 'token'} class:on={mode === 'token'} disabled={busy && !code} onclick={() => (mode = 'token')}>Token</button>
    </div>
  {/if}

  {#if browser && mode === 'browser'}
    {#if code}
      <p>Enter this code on GitHub, in the page that just opened:</p>
      <div class="code">
        <span class="mono">{code.userCode}</span>
        <button class="btn small" onclick={copyCode}><Copy size={13} /> {copied ? 'Copied' : 'Copy'}</button>
      </div>
      <p class="hint">
        Page didn't open? <button class="link" onclick={() => void ipc.openUrl(code!.verificationUri)}>{code.verificationUri}</button>
      </p>
      <p class="waiting">Waiting for you to approve on GitHub…</p>
    {:else}
      <p>Headspace opens github.com in your browser and shows a code to enter there. You approve access on GitHub; your password never passes through Headspace.</p>
      <p class="hint">For GitHub Enterprise, use a token.</p>
    {/if}
    {#if error}<p class="error">{error}</p>{/if}
    <div class="footer">
      <button class="btn" onclick={() => (accounts.signIn = null)}>Cancel</button>
      {#if !code}<button class="btn primary" disabled={busy} onclick={startBrowser}>Sign In with Browser</button>{/if}
    </div>
  {:else}
    <form onsubmit={addToken}>
      {#if service !== 'bitbucket'}
        <label class="field">
          <span class="legend">Server</span>
          <input type="text" bind:value={host} placeholder={defaultHost(service)} spellcheck="false" autocomplete="off" />
          {#if ownServer}<span class="hint">{service === 'github' ? 'GitHub Enterprise' : 'Self-managed GitLab'}: the server's name, like {service}.example.com, with its path if it has one (example.com/{service}).</span>{/if}
        </label>
      {:else}
        <label class="field">
          <span class="legend">Atlassian account email</span>
          <input type="email" bind:value={email} placeholder="you@example.com" spellcheck="false" autocomplete="off" />
          <span class="hint">Bitbucket's API wants it with the token.</span>
        </label>
      {/if}
      <label class="field">
        <span class="legend">{service === 'bitbucket' ? 'API token' : 'Personal access token'}</span>
        <input type="password" bind:value={token} placeholder={help.placeholder} spellcheck="false" autocomplete="off" />
        <span class="hint">
          Needs the {#each help.scopes as sc, i (sc)}{i ? (i === help.scopes.length - 1 ? ' and ' : ', ') : ''}<span class="mono">{sc}</span>{/each}
          {help.scopes.length === 1 ? 'scope' : 'scopes'}.
          <button type="button" class="link" onclick={() => void ipc.openUrl(help.url)}>Create a token <ExternalLink size={11} /></button>
        </span>
      </label>
      {#if error}<p class="error">{error}</p>{/if}
      <div class="footer">
        <button type="button" class="btn" onclick={() => (accounts.signIn = null)}>Cancel</button>
        <button class="btn primary" disabled={busy || !token.trim() || (service === 'bitbucket' ? !email.trim() : !host.trim())}>{busy ? 'Checking…' : 'Sign In'}</button>
      </div>
    </form>
  {/if}
</dialog>

<style>
  dialog {
    width: 420px;
    padding: 20px;
    color: var(--fg);
    background: var(--bg-elevated);
    border: 1px solid var(--border);
    border-radius: 10px;
    box-shadow: 0 12px 40px rgba(0, 0, 0, 0.25);
  }
  dialog::backdrop {
    background: rgba(0, 0, 0, 0.2);
  }
  h2 {
    margin: 0 0 12px;
    font-size: 15px;
  }
  p {
    margin: 0 0 10px;
    line-height: 1.45;
  }
  .segmented {
    display: flex;
    margin-bottom: 12px;
    padding: 2px;
    background: var(--bg-chip);
    border: 1px solid var(--border);
    border-radius: 7px;
  }
  .segmented button {
    flex: 1;
    height: 24px;
    font: inherit;
    font-size: 12.5px;
    color: var(--fg-muted);
    background: none;
    border: none;
    border-radius: 5px;
  }
  .segmented button.on {
    color: var(--fg);
    background: var(--bg-active);
  }
  .code {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 10px;
    padding: 10px 12px;
    background: var(--bg-chip);
    border: 1px solid var(--border);
    border-radius: 8px;
  }
  .code .mono {
    font-size: 22px;
    letter-spacing: 2px;
    user-select: text;
    -webkit-user-select: text;
  }
  .mono {
    font-family: var(--font-mono);
  }
  .waiting {
    color: var(--fg-muted);
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin-bottom: 12px;
  }
  .legend {
    font-weight: 600;
  }
  .hint {
    font-size: 12px;
    color: var(--fg-muted);
  }
  .link {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    padding: 0;
    font: inherit;
    color: var(--accent);
    background: none;
    border: none;
  }
  .error {
    color: var(--danger);
    white-space: pre-wrap;
  }
  .footer {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 6px;
  }
</style>
