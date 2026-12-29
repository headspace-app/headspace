<script lang="ts">
  // The Preferences window: General (automatic fetch), Appearance (theme, text size),
  // Accounts, Git (name and email, git executable), Diff, Tools (terminal) and Shortcuts.
  // Changes apply at once, in every window (lib/sync.ts); settings are saved to
  // settings.toml, diff options with the diff views.
  import { RotateCcw } from '@lucide/svelte';
  import { emitTo } from '@tauri-apps/api/event';
  import { open, save } from '@tauri-apps/plugin-dialog';
  import { WebviewWindow } from '@tauri-apps/api/webviewWindow';
  import { onMount } from 'svelte';
  import AccountsSection from '../accounts/AccountsSection.svelte';
  import { acceleratorFromEvent, displayAccelerator, withShortcut } from '../accelerator';
  import { acceleratorOf, importShortcuts, MENUS, setShortcut, shortcutConflict, type Command } from '../commands';
  import { CONTEXT_STEPS, diffPrefs, saveDiffPrefs, type DiffPrefs } from '../diff/prefs.svelte';
  import * as ipc from '../ipc';
  import { DEFAULT_TERMINAL, isMac, platform, TERMINALS } from '../platform';
  import { defaultSubmodules, settings, type Settings, type SubmoduleSettings, type ThemeSetting } from '../settings.svelte';
  import { BASE_FONT_SIZE } from '../theme';


  type Section = 'general' | 'appearance' | 'accounts' | 'git' | 'diff' | 'tools' | 'shortcuts';
  const SECTIONS: { id: Section; label: string }[] = [
    { id: 'general', label: 'General' },
    { id: 'appearance', label: 'Appearance' },
    { id: 'accounts', label: 'Accounts' },
    { id: 'git', label: 'Git' },
    { id: 'diff', label: 'Diff' },
    { id: 'tools', label: 'Tools' },
    { id: 'shortcuts', label: 'Shortcuts' },
  ];
  let section = $state<Section>('general');
  let error = $state<string | null>(null);

  let gitPath = $state('');
  let terminal = $state('');
  let identity = $state({ name: '', email: '' });
  let identitySaved = $state({ name: '', email: '' });
  let identityNote = $state<string | null>(null);
  let recording = $state<string | null>(null);
  let recordNote = $state<string | null>(null);

  // The menu bar takes its shortcut keys before the page sees them: off while recording.
  let menuOff = false;
  $effect(() => {
    const off = recording !== null;
    if (!isMac || off === menuOff) return;
    menuOff = off;
    void ipc.menuShortcuts(!off).catch(() => {});
  });

  onMount(() => {
    void settings
      .load()
      .then(() => {
        gitPath = settings.current.git?.executable ?? '';
        terminal = settings.current.tools?.terminal ?? '';
      })
      .catch((e) => (error = `Could not read settings: ${e}`));
    void ipc
      .gitIdentity()
      .then((i) => {
        identity = { ...i };
        identitySaved = { ...i };
      })
      .catch(() => {});
  });

  async function update(change: (s: Settings) => void) {
    error = null;
    const next = $state.snapshot(settings.current) as Settings;
    change(next);
    await settings.save(next).catch((e) => (error = `Could not save settings: ${e}`));
  }

  const themes: { value: ThemeSetting; label: string }[] = [
    { value: 'system', label: 'System' },
    { value: 'light', label: 'Light' },
    { value: 'dark', label: 'Dark' },
  ];
  const FETCH: { value: number; label: string }[] = [
    { value: 0, label: 'Never' },
    { value: 5, label: 'Every 5 minutes' },
    { value: 10, label: 'Every 10 minutes' },
    { value: 15, label: 'Every 15 minutes' },
    { value: 30, label: 'Every 30 minutes' },
    { value: 60, label: 'Every hour' },
  ];
  const SIZES = [11, 12, 13, 14, 15, 16, 18];

  function setDiff(change: Partial<DiffPrefs>) {
    Object.assign(diffPrefs, change);
    saveDiffPrefs();
  }

  let info = $state<ipc.AppInfo | null>(null);
  onMount(() => void ipc.appInfo().then((i) => (info = i)).catch(() => {}));

  /** The main window checks and shows the result. */
  async function checkNow() {
    await emitTo('main', 'menu', 'check-updates').catch(() => {});
    const main = await WebviewWindow.getByLabel('main');
    await main?.setFocus().catch(() => {});
  }

  async function saveIdentity() {
    identityNote = null;
    try {
      await ipc.gitSetIdentity(identity.name, identity.email);
      identitySaved = { ...identity };
      identityNote = 'Saved to your global git config.';
    } catch (e) {
      identityNote = String(e);
    }
  }

  const shortcuts = $derived(settings.current.shortcuts ?? {});
  const submodules = $derived({ ...defaultSubmodules(), ...settings.current.git?.submodules });
  function setSubmodules(change: Partial<SubmoduleSettings>) {
    void update((s) => (s.git = { ...s.git, submodules: { ...defaultSubmodules(), ...s.git?.submodules, ...change } }));
  }

  // ---- Shortcut files: the changes from the defaults, to take to another computer.
  async function exportShortcuts() {
    recordNote = null;
    const path = await save({ title: 'Export Shortcuts', defaultPath: 'headspace-shortcuts.json', filters: [{ name: 'Shortcuts', extensions: ['json'] }] });
    if (!path) return;
    try {
      await ipc.shortcutsExport(path, shortcuts);
      recordNote = `Exported ${Object.keys(shortcuts).length} changed ${Object.keys(shortcuts).length === 1 ? 'shortcut' : 'shortcuts'}.`;
    } catch (e) {
      error = String(e);
    }
  }

  async function importFile() {
    recordNote = null;
    const path = await open({ title: 'Import Shortcuts', multiple: false, directory: false, filters: [{ name: 'Shortcuts', extensions: ['json'] }] });
    if (typeof path !== 'string') return;
    try {
      const { shortcuts: next, skipped } = importShortcuts(await ipc.shortcutsImport(path));
      await update((s) => (s.shortcuts = next));
      const n = Object.keys(next).length;
      recordNote = `Imported ${n} ${n === 1 ? 'shortcut' : 'shortcuts'}; the others are the defaults.${skipped ? ` ${skipped} ${skipped === 1 ? 'entry was' : 'entries were'} left out (unknown commands or keys).` : ''}`;
    } catch (e) {
      error = String(e);
    }
  }
  const groups = MENUS.map((g) => ({ label: g.label, items: g.items.filter((c): c is Command => c !== null) }));

  function record(e: KeyboardEvent, id: string) {
    e.preventDefault();
    e.stopPropagation();
    if (e.key === 'Escape') {
      recording = null;
      return;
    }
    if ((e.key === 'Backspace' || e.key === 'Delete') && !e.metaKey && !e.ctrlKey && !e.altKey) {
      void update((s) => (s.shortcuts = setShortcut(s.shortcuts ?? {}, id, '')));
      recording = null;
      return;
    }
    const accel = acceleratorFromEvent(e);
    if (!accel) return;
    const taken = shortcutConflict(id, accel, shortcuts);
    recordNote = taken ? `${displayAccelerator(accel)} was ${taken.label.replace(/…$/, '')}'s shortcut; it now has none.` : null;
    void update((s) => (s.shortcuts = setShortcut(s.shortcuts ?? {}, id, accel)));
    recording = null;
  }
</script>

<div class="prefs">
  <nav aria-label="Sections">
    {#each SECTIONS as s (s.id)}
      <button class:on={section === s.id} aria-current={section === s.id ? 'page' : undefined} onclick={() => (section = s.id)}>{s.label}</button>
    {/each}
  </nav>
  <div class="content">
    {#if section === 'general'}
      <h3>General</h3>
      <label class="field">
        <span class="legend">Fetch automatically</span>
        <select value={settings.current.general?.auto_fetch_minutes ?? 0} onchange={(e) => void update((s) => (s.general = { ...s.general, auto_fetch_minutes: Number(e.currentTarget.value) }))}>
          {#each FETCH as f (f.value)}<option value={f.value}>{f.label}</option>{/each}
        </select>
        <span class="hint">Open repositories fetch all their remotes in the background, so ahead/behind counts stay current. Remotes that need a password you'd type are skipped; signed-in accounts are used.</span>
      </label>
      <div class="field">
        <span class="legend">Updates</span>
        <label class="check"><input type="checkbox" checked={settings.current.general?.check_updates ?? true} onchange={(e) => void update((s) => (s.general = { ...s.general, check_updates: e.currentTarget.checked }))} /> Check for updates automatically</label>
        <div class="row">
          <button class="btn small" onclick={checkNow}>Check Now</button>
          <span class="hint">{info ? `Headspace ${info.version}${info.updatesConfigured ? '' : ' (development build: no updates)'}` : ''}</span>
        </div>
      </div>
    {:else if section === 'appearance'}
      <h3>Appearance</h3>
      <fieldset>
        <legend class="legend">Theme</legend>
        <div class="radios">
          {#each themes as t (t.value)}
            <label><input type="radio" name="theme" value={t.value} checked={settings.current.appearance.theme === t.value} onchange={() => void update((s) => (s.appearance.theme = t.value))} /> {t.label}</label>
          {/each}
        </div>
      </fieldset>
      <label class="field">
        <span class="legend">Text size</span>
        <select value={settings.current.appearance.font_size} onchange={(e) => void update((s) => (s.appearance.font_size = Number(e.currentTarget.value)))}>
          {#each SIZES as size (size)}<option value={size}>{size} pt{size === BASE_FONT_SIZE ? ' (default)' : ''}</option>{/each}
        </select>
        <span class="hint">Scales everything in Headspace's windows.</span>
      </label>
      <fieldset>
        <legend class="legend">Commit details in History</legend>
        <div class="radios">
          {#each [{ value: 'right', label: 'On the right' }, { value: 'below', label: 'Below' }] as const as d (d.value)}
            <label><input type="radio" name="commit-details" value={d.value} checked={settings.current.appearance.commit_details === d.value} onchange={() => void update((s) => (s.appearance.commit_details = d.value))} /> {d.label}</label>
          {/each}
        </div>
        <span class="hint">Below gives the commit list the whole width, one line per commit.</span>
      </fieldset>
    {:else if section === 'accounts'}
      <h3>Accounts</h3>
      <AccountsSection />
    {:else if section === 'git'}
      <h3>Git</h3>
      <div class="field">
        <span class="legend">Your name and email for commits</span>
        <div class="pair">
          <input type="text" placeholder="Name" bind:value={identity.name} spellcheck="false" />
          <input type="email" placeholder="Email" bind:value={identity.email} spellcheck="false" />
        </div>
        <div class="row">
          <button class="btn small" disabled={identity.name === identitySaved.name && identity.email === identitySaved.email} onclick={saveIdentity}>Save</button>
          <span class="hint">{identityNote ?? 'From your global git config (~/.gitconfig), used by every repository without its own.'}</span>
        </div>
      </div>
      <label class="field">
        <span class="legend">Git executable</span>
        <input type="text" bind:value={gitPath} onchange={() => void update((s) => (s.git = { ...s.git, executable: gitPath.trim() || null }))} placeholder="git (found on PATH)" spellcheck="false" />
        <span class="hint">Leave empty to use the git on your PATH. Takes effect for new operations.</span>
      </label>
      <div class="field">
        <span class="legend">Submodules</span>
        <label class="check"
          ><input type="checkbox" checked={submodules.follow} onchange={(e) => setSubmodules({ follow: e.currentTarget.checked })} /> Keep submodules in step: cloning, pulling and switching branches also update them</label
        >
        <label class="check"
          ><input type="checkbox" checked={submodules.recursive} onchange={(e) => setSubmodules({ recursive: e.currentTarget.checked })} /> Include nested submodules (submodules of submodules)</label
        >
        <span class="hint">Without the first, submodules change only with Update Submodules in the sidebar. The second sets how deep Update Submodules and cloning go; pulling and switching follow git's own setting.</span>
      </div>
    {:else if section === 'diff'}
      <h3>Diff</h3>
      <p class="hint">Also changed with the buttons above each diff.</p>
      <label class="check"><input type="checkbox" checked={diffPrefs.split} onchange={(e) => setDiff({ split: e.currentTarget.checked })} /> Side by side</label>
      <label class="check"><input type="checkbox" checked={diffPrefs.wrap} onchange={(e) => setDiff({ wrap: e.currentTarget.checked })} /> Wrap long lines</label>
      <label class="check"><input type="checkbox" checked={diffPrefs.ignoreWhitespace} onchange={(e) => setDiff({ ignoreWhitespace: e.currentTarget.checked })} /> Ignore whitespace changes</label>
      <label class="field narrow">
        <span class="legend">Context lines</span>
        <select value={diffPrefs.context === null ? 'all' : String(diffPrefs.context)} onchange={(e) => setDiff({ context: e.currentTarget.value === 'all' ? null : Number(e.currentTarget.value) })}>
          {#each CONTEXT_STEPS as n (n)}<option value={String(n)}>{n}</option>{/each}
          <option value="all">Entire file</option>
        </select>
      </label>
    {:else if section === 'tools'}
      <h3>Tools</h3>
      <label class="field">
        <span class="legend">Terminal app</span>
        <input type="text" list="terminals" bind:value={terminal} onchange={() => void update((s) => (s.tools = { ...s.tools, terminal: terminal.trim() }))} placeholder={DEFAULT_TERMINAL[platform]} spellcheck="false" />
        <datalist id="terminals">{#each TERMINALS[platform] as t (t)}<option value={t}></option>{/each}</datalist>
        <span class="hint">Opened in the repository folder by {withShortcut("the toolbar's Terminal button", acceleratorOf('open-terminal'))}.</span>
      </label>
    {:else}
      <h3>Shortcuts</h3>
      <p class="hint">Click a shortcut and press the new keys. Backspace removes it, Escape cancels. Export and Import take your changes to another computer.</p>
      {#if recordNote}<p class="hint note">{recordNote}</p>{/if}
      <div class="shortcuts">
        {#each groups as g (g.label)}
          <div class="group">{g.label}</div>
          {#each g.items as c (c.id)}
            {@const accel = acceleratorOf(c.id, shortcuts)}
            {@const changed = c.id in shortcuts}
            <div class="shortcut">
              <span class="name">{c.label.replace(/…$/, '')}</span>
              <button
                class="keys"
                class:recording={recording === c.id}
                class:changed
                onclick={() => (recording = recording === c.id ? null : c.id)}
                onkeydown={(e) => recording === c.id && record(e, c.id)}
                onblur={() => recording === c.id && (recording = null)}
              >
                {recording === c.id ? 'Press keys…' : accel ? displayAccelerator(accel) : '—'}
              </button>
              <button class="reset" title="Use the default" aria-label="Use the default shortcut for {c.label}" disabled={!changed} onclick={() => void update((s) => (s.shortcuts = setShortcut(s.shortcuts ?? {}, c.id, undefined)))}><RotateCcw size={12} /></button>
            </div>
          {/each}
        {/each}
      </div>
      <div class="row">
        <button class="btn small" disabled={!Object.keys(shortcuts).length} onclick={() => void update((s) => (s.shortcuts = {}))}>Restore All Defaults</button>
        <span class="spacer"></span>
        <button class="btn small" onclick={() => void importFile()}>Import…</button>
        <button class="btn small" onclick={() => void exportShortcuts()}>Export…</button>
      </div>
    {/if}
    {#if error}<p class="error">{error}</p>{/if}
  </div>
</div>

<style>
  .prefs {
    flex: 1;
    min-height: 0;
    display: flex;
    color: var(--fg);
    background: var(--bg-elevated);
  }
  nav {
    flex: none;
    width: 170px;
    padding: 16px 8px;
    background: var(--bg-sidebar);
    border-right: 1px solid var(--border);
  }
  nav button {
    display: block;
    width: 100%;
    height: 28px;
    padding: 0 10px;
    font: inherit;
    color: var(--fg);
    text-align: left;
    background: none;
    border: none;
    border-radius: 6px;
  }
  nav button:hover {
    background: var(--bg-hover);
  }
  nav button.on {
    color: var(--selection-fg);
    background: var(--selection);
  }
  .content {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    padding: 16px 20px;
    overflow: auto;
  }
  h3 {
    margin: 0 0 14px;
    font-size: 15px;
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 5px;
    margin-bottom: 16px;
    max-width: 440px;
  }
  .field.narrow {
    max-width: 200px;
  }
  .field select {
    align-self: flex-start;
    min-width: 180px;
    height: 28px;
  }
  .field input {
    height: 28px;
  }
  .legend {
    font-weight: 600;
  }
  fieldset {
    margin: 0 0 16px;
    padding: 0;
    border: none;
  }
  .radios {
    display: flex;
    gap: 16px;
    margin-top: 6px;
  }
  .hint {
    margin: 0;
    font-size: 12px;
    color: var(--fg-muted);
  }
  .note {
    margin-bottom: 8px;
    color: var(--warning);
  }
  .pair {
    display: flex;
    gap: 8px;
  }
  .pair input {
    flex: 1;
    min-width: 0;
  }
  .spacer {
    flex: 1;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-top: 6px;
  }
  .check {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 8px;
  }
  .shortcuts {
    margin: 8px 0;
  }
  .group {
    margin: 10px 0 4px;
    font-size: 11px;
    font-weight: 600;
    color: var(--fg-muted);
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }
  .shortcut {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 30px;
    border-bottom: 1px solid var(--border);
  }
  .name {
    flex: 1;
  }
  .keys {
    min-width: 120px;
    height: 24px;
    padding: 0 10px;
    font: inherit;
    font-size: 12.5px;
    color: var(--fg);
    text-align: center;
    background: var(--bg-chip);
    border: 1px solid var(--border);
    border-radius: 5px;
  }
  .keys.changed {
    font-weight: 600;
  }
  .keys.recording {
    color: var(--accent);
    border-color: var(--accent);
  }
  .reset {
    display: flex;
    padding: 4px;
    color: var(--fg-muted);
    background: none;
    border: none;
    border-radius: 4px;
  }
  .reset:disabled {
    visibility: hidden;
  }
  .reset:hover {
    color: var(--fg);
    background: var(--bg-hover);
  }
  .error {
    color: var(--danger);
  }
</style>
