<script lang="ts">
  // Preferences: appearance, accounts, the terminal app and git. More arrive with the
  // features they configure (the full Preferences window is planned for phase 7).
  import AccountsSection from '../accounts/AccountsSection.svelte';
  import { withShortcut } from '../accelerator';
  import { acceleratorOf } from '../commands';
  import { DEFAULT_TERMINAL, platform, TERMINALS } from '../platform';
  import { settings, type ThemeSetting } from '../settings.svelte';

  let { open = $bindable(false) }: { open: boolean } = $props();
  let dialog: HTMLDialogElement;
  let error = $state<string | null>(null);

  $effect(() => {
    if (open && !dialog.open) dialog.showModal();
    if (!open && dialog.open) dialog.close();
  });

  const themes: { value: ThemeSetting; label: string }[] = [
    { value: 'system', label: 'System' },
    { value: 'light', label: 'Light' },
    { value: 'dark', label: 'Dark' },
  ];

  const terminals = TERMINALS[platform];
  let terminal = $state('');
  let gitPath = $state('');
  $effect(() => {
    if (open) {
      terminal = settings.current.tools?.terminal ?? '';
      gitPath = settings.current.git?.executable ?? '';
    }
  });

  async function setGit() {
    error = null;
    const next = $state.snapshot(settings.current);
    next.git = { ...next.git, executable: gitPath.trim() || null };
    await settings.save(next).catch((e) => (error = `Could not save settings: ${e}`));
  }

  async function setTerminal() {
    error = null;
    const next = $state.snapshot(settings.current);
    // Empty: the platform's default.
    next.tools = { ...next.tools, terminal: terminal.trim() };
    await settings.save(next).catch((e) => (error = `Could not save settings: ${e}`));
  }

  async function setTheme(theme: ThemeSetting) {
    error = null;
    const next = $state.snapshot(settings.current);
    next.appearance.theme = theme;
    await settings.save(next).catch((e) => (error = `Could not save settings: ${e}`));
  }
</script>

<dialog bind:this={dialog} onclose={() => (open = false)}>
  <h2>Settings</h2>
  <fieldset>
    <legend>Appearance</legend>
    {#each themes as t (t.value)}
      <label>
        <input
          type="radio"
          name="theme"
          value={t.value}
          checked={settings.current.appearance.theme === t.value}
          onchange={() => setTheme(t.value)}
        />
        {t.label}
      </label>
    {/each}
  </fieldset>
  <div class="field">
    <span class="legend">Accounts</span>
    <AccountsSection />
  </div>
  <label class="field">
    <span class="legend">Terminal app</span>
    <input
      type="text"
      list="terminals"
      bind:value={terminal}
      onchange={setTerminal}
      placeholder={DEFAULT_TERMINAL[platform]}
      spellcheck="false"
    />
    <datalist id="terminals">
      {#each terminals as t (t)}<option value={t}></option>{/each}
    </datalist>
    <span class="hint"
      >Opened in the repository folder by {withShortcut("the toolbar's Terminal button", acceleratorOf('open-terminal'))}.</span
    >
  </label>
  <label class="field">
    <span class="legend">Git executable</span>
    <input type="text" bind:value={gitPath} onchange={setGit} placeholder="git (found on PATH)" spellcheck="false" />
    <span class="hint">Leave empty to use the git on your PATH. Takes effect for new operations.</span>
  </label>
  {#if error}<p class="error">{error}</p>{/if}
  <div class="footer"><button class="btn primary" onclick={() => (open = false)}>Done</button></div>
</dialog>

<style>
  dialog {
    width: 400px;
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
  fieldset {
    display: flex;
    gap: 16px;
    margin: 0;
    padding: 0;
    border: none;
  }
  legend,
  .legend {
    margin-bottom: 8px;
    color: var(--fg-muted);
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin-top: 18px;
  }
  .field .legend {
    margin-bottom: 0;
  }
  .field input {
    width: 100%;
  }
  .hint {
    font-size: 12px;
    color: var(--fg-muted);
  }
  label {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .error {
    color: var(--danger);
  }
  .footer {
    display: flex;
    justify-content: flex-end;
    margin-top: 20px;
  }
</style>
