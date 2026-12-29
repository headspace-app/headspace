<script lang="ts">
  // The Preferences window: the sections on the left, the open one's settings in groups on the
  // right. General (automatic fetch), Appearance (theme, text size, commit details),
  // Accounts, Git (name and email, git executable), Diff, Tools (terminal) and Shortcuts.
  // Changes apply at once, in every window (lib/sync.ts); settings are saved to
  // settings.toml, diff options with the diff views.
  import { CircleUserRound, FileDiff, GitBranch, Keyboard, Palette, RotateCcw, Settings as Gear, Wrench } from '@lucide/svelte';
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
  import Choice from './Choice.svelte';
  import Group from './Group.svelte';
  import Row from './Row.svelte';
  import Switch from './Switch.svelte';

  type Section = 'general' | 'appearance' | 'accounts' | 'git' | 'diff' | 'tools' | 'shortcuts';
  const SECTIONS: { id: Section; label: string; icon: typeof Gear }[] = [
    { id: 'general', label: 'General', icon: Gear },
    { id: 'appearance', label: 'Appearance', icon: Palette },
    { id: 'accounts', label: 'Accounts', icon: CircleUserRound },
    { id: 'git', label: 'Git', icon: GitBranch },
    { id: 'diff', label: 'Diff', icon: FileDiff },
    { id: 'tools', label: 'Tools', icon: Wrench },
    { id: 'shortcuts', label: 'Shortcuts', icon: Keyboard },
  ];
  let section = $state<Section>('general');
  let error = $state<string | null>(null);
  const title = $derived(SECTIONS.find((s) => s.id === section)?.label);

  function show(id: Section) {
    if (id === section) return;
    section = id;
    error = null;
    recordNote = null;
  }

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
  const DETAILS = [
    { value: 'right', label: 'On the right' },
    { value: 'below', label: 'Below' },
  ] as const;
  const DIFF_LAYOUTS = [
    { value: 'inline', label: 'Inline' },
    { value: 'split', label: 'Split' },
  ] as const;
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
  <aside>
    <!-- Under the traffic lights on macOS; other systems draw their own title bar. -->
    {#if isMac}<div class="lights" data-tauri-drag-region></div>{/if}
    <nav aria-label="Sections">
      {#each SECTIONS as s (s.id)}
        <button class:on={section === s.id} aria-current={section === s.id ? 'page' : undefined} onclick={() => show(s.id)}><s.icon size={16} strokeWidth={1.7} />{s.label}</button>
      {/each}
    </nav>
  </aside>
  <main>
    <header data-tauri-drag-region>
      <h2 data-tauri-drag-region>{title}</h2>
      {#if section === 'shortcuts'}
        <button class="btn" disabled={!Object.keys(shortcuts).length} onclick={() => void update((s) => (s.shortcuts = {}))}>Restore Defaults</button>
        <button class="btn" onclick={() => void importFile()}>Import…</button>
        <button class="btn" onclick={() => void exportShortcuts()}>Export…</button>
      {/if}
    </header>
    <!-- Over the settings, so they show however far those are scrolled. -->
    {#if error}<p class="notice error" role="alert">{error}</p>{/if}
    {#if recordNote}<p class="notice" role="status">{recordNote}</p>{/if}
    {#key section}
      <div class="content">
        {#if section === 'general'}
          <Group note="Remotes that need a password you'd type are skipped; signed-in accounts are used.">
            <Row id="auto-fetch" label="Fetch automatically" hint="Keeps the counts of commits to pull and push current in open repositories.">
              <select id="auto-fetch" aria-describedby="auto-fetch-hint" value={settings.current.general?.auto_fetch_minutes ?? 0} onchange={(e) => void update((s) => (s.general = { ...s.general, auto_fetch_minutes: Number(e.currentTarget.value) }))}>
                {#each FETCH as f (f.value)}<option value={f.value}>{f.label}</option>{/each}
              </select>
            </Row>
          </Group>
          <Group title="Updates">
            <Row id="check-updates" label="Check for updates automatically">
              <Switch id="check-updates" checked={settings.current.general?.check_updates ?? true} onchange={(on) => void update((s) => (s.general = { ...s.general, check_updates: on }))} />
            </Row>
            <Row label={info ? `Headspace ${info.version}` : 'Headspace'} hint={info && !info.updatesConfigured ? 'Development build: no updates.' : undefined}>
              <button class="btn" onclick={checkNow}>Check Now</button>
            </Row>
          </Group>
        {:else if section === 'appearance'}
          <Group>
            <Row label="Theme">
              <Choice name="theme" label="Theme" value={settings.current.appearance.theme} options={themes} onchange={(v) => void update((s) => (s.appearance.theme = v))} />
            </Row>
            <Row id="text-size" label="Text size" hint="Scales everything in Headspace's windows.">
              <select id="text-size" aria-describedby="text-size-hint" value={settings.current.appearance.font_size} onchange={(e) => void update((s) => (s.appearance.font_size = Number(e.currentTarget.value)))}>
                {#each SIZES as size (size)}<option value={size}>{size} pt{size === BASE_FONT_SIZE ? ' (default)' : ''}</option>{/each}
              </select>
            </Row>
          </Group>
          <Group title="History">
            <Row label="Commit details" hint="Below gives the commit list the whole width, one line per commit.">
              <Choice name="commit-details" label="Commit details" value={settings.current.appearance.commit_details} options={DETAILS} onchange={(v) => void update((s) => (s.appearance.commit_details = v))} />
            </Row>
          </Group>
        {:else if section === 'accounts'}
          <AccountsSection />
        {:else if section === 'git'}
          <Group title="Your name and email for commits">
            <Row id="git-name" label="Name">
              <input id="git-name" type="text" bind:value={identity.name} spellcheck="false" />
            </Row>
            <Row id="git-email" label="Email">
              <input id="git-email" type="email" bind:value={identity.email} spellcheck="false" />
            </Row>
            <div class="save">
              <span role="status">{identityNote ?? 'In your global git config (~/.gitconfig), used by every repository without its own.'}</span>
              <button class="btn primary" disabled={identity.name === identitySaved.name && identity.email === identitySaved.email} onclick={saveIdentity}>Save</button>
            </div>
          </Group>
          <Group title="Submodules">
            <Row id="submodules-follow" label="Keep submodules in step" hint="Cloning, pulling and switching branches also update them. Otherwise only Update Submodules in the sidebar does.">
              <Switch id="submodules-follow" checked={submodules.follow} onchange={(on) => setSubmodules({ follow: on })} />
            </Row>
            <Row id="submodules-nested" label="Include nested submodules" hint="When cloning and with Update Submodules. Pulling and switching follow git's own setting.">
              <Switch id="submodules-nested" checked={submodules.recursive} onchange={(on) => setSubmodules({ recursive: on })} />
            </Row>
          </Group>
          <Group title="Advanced">
            <Row id="git-path" label="Git executable" hint="Empty uses the git on your PATH. Takes effect for new operations.">
              <input id="git-path" aria-describedby="git-path-hint" type="text" bind:value={gitPath} onchange={() => void update((s) => (s.git = { ...s.git, executable: gitPath.trim() || null }))} placeholder="git (found on PATH)" spellcheck="false" />
            </Row>
          </Group>
        {:else if section === 'diff'}
          <Group note="Also over each diff: Inline and Split, and the others in its ⋯ menu.">
            <Row label="Layout" hint="Split shows the old and new file side by side.">
              <Choice name="diff-layout" label="Layout" value={diffPrefs.split ? 'split' : 'inline'} options={DIFF_LAYOUTS} onchange={(v) => setDiff({ split: v === 'split' })} />
            </Row>
            <Row id="diff-wrap" label="Wrap long lines">
              <Switch id="diff-wrap" checked={diffPrefs.wrap} onchange={(on) => setDiff({ wrap: on })} />
            </Row>
            <Row id="diff-whitespace" label="Ignore whitespace changes">
              <Switch id="diff-whitespace" checked={diffPrefs.ignoreWhitespace} onchange={(on) => setDiff({ ignoreWhitespace: on })} />
            </Row>
            <Row id="diff-context" label="Context lines" hint="Unchanged lines shown around each change.">
              <select id="diff-context" aria-describedby="diff-context-hint" value={diffPrefs.context === null ? 'all' : String(diffPrefs.context)} onchange={(e) => setDiff({ context: e.currentTarget.value === 'all' ? null : Number(e.currentTarget.value) })}>
                {#each CONTEXT_STEPS as n (n)}<option value={String(n)}>{n}</option>{/each}
                <option value="all">Entire file</option>
              </select>
            </Row>
          </Group>
        {:else if section === 'tools'}
          <Group>
            <Row id="terminal" label="Terminal app" hint="{withShortcut('Open in Terminal', acceleratorOf('open-terminal'))} opens it in the repository folder.">
              <input id="terminal" aria-describedby="terminal-hint" type="text" list="terminals" bind:value={terminal} onchange={() => void update((s) => (s.tools = { ...s.tools, terminal: terminal.trim() }))} placeholder={DEFAULT_TERMINAL[platform]} spellcheck="false" />
              <datalist id="terminals">{#each TERMINALS[platform] as t (t)}<option value={t}></option>{/each}</datalist>
            </Row>
          </Group>
        {:else}
          <p class="intro">Click a shortcut and press the new keys. Backspace removes it, Escape cancels. Export and Import take your changes to another computer.</p>
          {#each groups as g (g.label)}
            <Group title={g.label}>
              {#each g.items as c (c.id)}
                {@const accel = acceleratorOf(c.id, shortcuts)}
                {@const changed = c.id in shortcuts}
                {@const name = c.label.replace(/…$/, '')}
                <div class="shortcut">
                  <span class="name">{name}</span>
                  <button class="reset" title="Use the default" aria-label="Use the default shortcut for {name}" disabled={!changed} onclick={() => void update((s) => (s.shortcuts = setShortcut(s.shortcuts ?? {}, c.id, undefined)))}><RotateCcw size={13} /></button>
                  <button
                    class="keys"
                    class:recording={recording === c.id}
                    class:changed
                    class:none={!accel}
                    aria-label="Shortcut for {name}: {recording === c.id ? 'press keys' : accel ? displayAccelerator(accel) : 'none'}"
                    onclick={() => (recording = recording === c.id ? null : c.id)}
                    onkeydown={(e) => recording === c.id && record(e, c.id)}
                    onblur={() => recording === c.id && (recording = null)}
                  >
                    {recording === c.id ? 'Press keys…' : accel ? displayAccelerator(accel) : 'None'}
                  </button>
                </div>
              {/each}
            </Group>
          {/each}
        {/if}
      </div>
    {/key}
  </main>
</div>

<style>
  .prefs {
    flex: 1;
    min-height: 0;
    display: flex;
  }
  aside {
    flex: none;
    display: flex;
    flex-direction: column;
    width: 190px;
    background: var(--bg-sidebar);
    border-right: 1px solid var(--border);
  }
  .lights {
    flex: none;
    height: 46px;
  }
  nav {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 10px;
  }
  nav button {
    display: flex;
    align-items: center;
    gap: 9px;
    height: 30px;
    padding: 0 10px;
    font: inherit;
    color: var(--fg);
    text-align: left;
    background: none;
    border: none;
    border-radius: 7px;
  }
  nav button :global(svg) {
    flex: none;
    color: var(--fg-muted);
  }
  nav button:hover {
    background: var(--bg-hover);
  }
  nav button.on {
    font-weight: 600;
    background: var(--bg-active);
  }
  nav button.on :global(svg) {
    color: var(--accent);
  }
  main {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  header {
    flex: none;
    display: flex;
    align-items: center;
    gap: 8px;
    height: 52px;
    padding: 0 24px;
    box-sizing: border-box;
    border-bottom: 1px solid var(--border);
  }
  h2 {
    flex: 1;
    margin: 0;
    font-size: 15px;
    font-weight: 600;
  }
  .notice {
    flex: none;
    margin: 0;
    padding: 8px 24px;
    font-size: 12px;
    background: var(--bg-field);
    border-bottom: 1px solid var(--border);
  }
  .error {
    color: var(--danger);
  }
  .content {
    flex: 1;
    min-height: 0;
    padding: 20px 24px 4px;
    overflow: auto;
  }
  select,
  input {
    flex: none;
    height: 28px;
  }
  select {
    min-width: 150px;
  }
  input {
    width: 230px;
  }
  .save {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 8px 14px;
  }
  .save span {
    flex: 1;
    font-size: 12px;
    color: var(--fg-muted);
  }
  .intro {
    margin: 0 2px 18px;
    font-size: 12px;
    color: var(--fg-muted);
  }
  .shortcut {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 38px;
    padding: 0 14px;
  }
  .name {
    flex: 1;
    min-width: 0;
  }
  .keys {
    min-width: 104px;
    height: 24px;
    padding: 0 10px;
    font: inherit;
    font-size: 12px;
    color: var(--fg);
    background: var(--bg-pill);
    border: 1px solid transparent;
    border-radius: 6px;
  }
  .keys:hover {
    border-color: var(--border-strong);
  }
  .keys.none {
    color: var(--fg-muted);
    background: none;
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
    padding: 5px;
    color: var(--fg-muted);
    background: none;
    border: none;
    border-radius: 5px;
  }
  .reset:disabled {
    visibility: hidden;
  }
  .reset:hover {
    color: var(--fg);
    background: var(--bg-hover);
  }
</style>
