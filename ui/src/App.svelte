<script lang="ts">
  import { onMount } from 'svelte';
  import { listen } from '@tauri-apps/api/event';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { acceleratorOf, commandForKey, MENUS, runCommand, type CommandHandlers } from './lib/commands';
  import * as ipc from './lib/ipc';
  import type { RepoChanged } from './lib/ipc';
  import { isMac, isWindows } from './lib/platform';
  import { popup, type MenuEntry } from './lib/ui/menu';
  import { Settings } from '@lucide/svelte';
  import { withShortcut } from './lib/accelerator';
  import Sidebar from './lib/layout/Sidebar.svelte';
  import WindowLead from './lib/layout/WindowLead.svelte';
  import WorkspaceSwitcher from './lib/layout/WorkspaceSwitcher.svelte';
  import TabBar from './lib/layout/TabBar.svelte';
  import Toolbar from './lib/layout/Toolbar.svelte';
  import { chooseAndOpen, editIdentity } from './lib/manager/actions';
  import StashDialog from './lib/changes/StashDialog.svelte';
  import CredentialDialog from './lib/remote/CredentialDialog.svelte';
  import * as actions from './lib/repo/actions';
  import FormDialog from './lib/ui/FormDialog.svelte';
  import RebaseDialog from './lib/rebase/RebaseDialog.svelte';
  import QuickLaunch from './lib/quick/QuickLaunch.svelte';
  import UpdateDialog from './lib/updates/UpdateDialog.svelte';
  import { flowMenu } from './lib/repo/linked';
  import { updates } from './lib/updates.svelte';
  import SignInDialog from './lib/accounts/SignInDialog.svelte';
  import { createPullRequest } from './lib/pulls/actions';
  import type { SelectCommit } from './lib/tools/windows';
  import CloneDialog from './lib/manager/CloneDialog.svelte';
  import ManagerSidebar from './lib/manager/ManagerSidebar.svelte';
  import Welcome from './lib/manager/Welcome.svelte';
  import RepoSummaryView from './lib/manager/RepoSummaryView.svelte';
  import RepoSidebar from './lib/repo/RepoSidebar.svelte';
  import RepoView from './lib/repo/RepoView.svelte';
  import { openPreferences } from './lib/settings/window';
  import { followOtherWindows } from './lib/windowSync';
  import { settings } from './lib/settings.svelte';
  import { tabs } from './lib/tabs.svelte';
  import { applyFontSize, applyTheme, systemQuery } from './lib/theme';
  import { panes, setPane } from './lib/ui/panes.svelte';
  import Splitter from './lib/ui/Splitter.svelte';
  import { workspace } from './lib/workspace.svelte';

  let sidebarVisible = $state(true);
  let cloneOpen = $state(false);
  let stashOpen = $state(false);
  let quickOpen = $state(false);
  let systemDark = $state(false);
  let gitProblem = $state<string | null>(null);

  const active = $derived(tabs.active);
  const repo = $derived(active?.kind === 'repo' ? active.repo : null);

  const handlers: CommandHandlers = {
    'new-tab': () => {
      tabs.openManager();
      workspace.persist();
    },
    'close-tab': () => tabs.activeId !== null && workspace.closeTab(tabs.activeId),
    'open-repository': () => void chooseAndOpen(),
    'clone-repository': () => (cloneOpen = true),
    'toggle-sidebar': () => (sidebarVisible = !sidebarVisible),
    'toggle-details': () => void settings.setCommitDetails().catch((e) => (workspace.message = `Could not save settings: ${e}`)),
    'show-changes': () => {
      if (repo) repo.view = 'changes';
    },
    'show-history': () => {
      if (repo) repo.view = 'commits';
    },
    find: () => {
      if (!repo) return;
      repo.view = 'commits';
      repo.searchFocus = true;
    },
    settings: () => void openPreferences().catch((e) => (workspace.message = `Could not open Preferences: ${e}`)),
    'quick-launch': () => (quickOpen = true),
    'check-updates': () => void updates.checkAndShow(),
    // Repository menu: only with an open repository and nothing else running.
    fetch: () => withRepo(actions.fetchDialog),
    pull: () => withRepo(actions.pullDialog),
    push: () => withRepo((r) => actions.pushDialog(r)),
    sync: () => withRepo(actions.sync),
    'new-branch': () => withRepo((r) => actions.newBranch(r)),
    stash: () => withRepo(() => (stashOpen = true)),
    'git-flow': () => withRepo((r) => flowMenu(r)),
    'new-pull-request': () => withRepo((r) => createPullRequest(r)),
    'open-terminal': () => withRepo(actions.openTerminal),
    'repo-identity': () => withRepo((r) => editIdentity(r.info.path)),
  };

  function withRepo(f: (r: NonNullable<typeof repo>) => unknown) {
    if (repo && !repo.busy) void f(repo);
  }

  // Automatic fetch (Preferences > General): every open repository that isn't busy, in
  // the background, using signed-in accounts and never asking for a password.
  $effect(() => {
    const minutes = settings.current.general?.auto_fetch_minutes ?? 0;
    if (!minutes) return;
    const timer = setInterval(() => {
      for (const r of tabs.repos) r.fetchQuietly();
    }, minutes * 60_000);
    return () => clearInterval(timer);
  });

  /** Windows and Linux: the menus of the macOS menu bar, from the title bar's button. */
  function appMenu(at: { x: number; y: number }) {
    const entries: MenuEntry[] = MENUS.map((g) => ({
      label: g.label,
      items: g.items.map((c): MenuEntry =>
        c ? { label: c.label, accelerator: acceleratorOf(c.id), action: () => runCommand(handlers, c.id) } : 'separator',
      ),
    }));
    entries.push('separator', { label: isWindows ? 'Exit' : 'Quit', action: () => void getCurrentWindow().close() });
    void popup(entries, at);
  }

  /** Windows and Linux: menu shortcuts (macOS's menu bar handles them there). */
  function onKeydown(e: KeyboardEvent) {
    if (isMac || e.defaultPrevented) return;
    // The webview's own reload and print keys would lose the app's state.
    if (!import.meta.env.DEV && (e.key === 'F5' || ((e.ctrlKey || e.metaKey) && (e.code === 'KeyR' || e.code === 'KeyP')))) {
      e.preventDefault();
    }
    // A dialog has its own keys.
    if (document.querySelector('dialog[open]')) return;
    const command = commandForKey(e);
    if (command) {
      e.preventDefault();
      runCommand(handlers, command.id);
    }
  }

  async function showCommit({ repoId, oid }: SelectCommit) {
    const tab = tabs.list.find((t) => t.kind === 'repo' && t.repo.id === repoId);
    if (!tab || tab.kind !== 'repo') return;
    tabs.activate(tab.id);
    void getCurrentWindow().setFocus();
    const r = tab.repo;
    // A commit hidden by the search filter: show all commits.
    if (r.filter) r.clearFilter();
    await r.selectOid(oid);
  }

  async function checkGit() {
    try {
      await ipc.gitCheck();
    } catch (e) {
      const install = isMac
        ? 'Install the Xcode Command Line Tools (xcode-select --install) or git from git-scm.com'
        : isWindows
          ? 'Install Git for Windows from git-scm.com'
          : "Install git with your distribution's package manager";
      gitProblem = `Git could not be run (${e}). ${install}, then restart Headspace.`;
    }
  }

  $effect(() => applyTheme(settings.current.appearance.theme, systemDark));
  $effect(() => applyFontSize(settings.current.appearance.font_size));

  onMount(() => {
    void settings.load().catch((e) => (settings.warning = `Could not load settings: ${e}`));
    void workspace.restore();
    void checkGit();
    void updates.init().catch(() => {});

    const query = systemQuery();
    systemDark = query.matches;
    const onSystem = (e: MediaQueryListEvent) => (systemDark = e.matches);
    query.addEventListener('change', onSystem);

    // The macOS menu bar stays usable while a dialog is open; its commands would act on the
    // tab behind the dialog (⌘W closing it, for one). Windows and Linux check this in onKeydown.
    const unlistenMenu = listen<string>('menu', (e) => {
      if (document.querySelector('dialog[open]')) return;
      runCommand(handlers, e.payload);
    });
    const unlistenRepo = listen<RepoChanged>('repo-changed', (e) => workspace.onRepoChanged(e.payload));
    // Blame and history windows ask to show a commit here.
    const unlistenSelect = listen<SelectCommit>('select-commit', (e) => void showCommit(e.payload));
    const stopSync = followOtherWindows();
    return () => {
      stopSync();
      query.removeEventListener('change', onSystem);
      void unlistenMenu.then((f) => f());
      void unlistenRepo.then((f) => f());
      void unlistenSelect.then((f) => f());
    };
  });
</script>

<svelte:window onkeydown={onKeydown} />

{#snippet lead()}
  <WindowLead {sidebarVisible} ontoggle={() => runCommand(handlers, 'toggle-sidebar')} onmenu={appMenu} />
{/snippet}

<div class="window">
  {#if sidebarVisible}
    <Sidebar width={panes.sidebar} header={lead}>
      {#if repo}
        {#key repo}<RepoSidebar {repo} />{/key}
      {:else}
        <ManagerSidebar />
      {/if}
      {#snippet footer()}
        <WorkspaceSwitcher />
        <button class="tool" title={withShortcut('Preferences', acceleratorOf('settings'))} aria-label="Preferences" onclick={() => runCommand(handlers, 'settings')}
          ><Settings size={16} strokeWidth={1.7} /></button
        >
      {/snippet}
    </Sidebar>
    <Splitter axis="x" size={panes.sidebar} min={180} max={480} onchange={(s) => setPane('sidebar', s)} />
  {/if}
  <div class="main">
    <Toolbar {repo} lead={sidebarVisible ? null : lead} oncommand={(id) => runCommand(handlers, id)} />
    {#if tabs.list.length > 1}
      <TabBar {tabs} onclose={(id) => workspace.closeTab(id)} onchange={() => workspace.persist()} />
    {/if}
    {#if settings.warning || gitProblem || workspace.message}
      <div class="warning">
        <span>{settings.warning ?? gitProblem ?? workspace.message}</span>
        <button
          class="btn"
          onclick={() => {
            if (settings.warning) settings.warning = null;
            else if (gitProblem) gitProblem = null;
            else workspace.message = null;
          }}>Dismiss</button
        >
      </div>
    {/if}
    <main class="content">
      {#if repo}
        {#key repo}<RepoView {repo} />{/key}
      {:else if workspace.selected}
        {#key workspace.selected}<RepoSummaryView path={workspace.selected} />{/key}
      {:else}
        <Welcome onclone={() => (cloneOpen = true)} />
      {/if}
    </main>
  </div>
</div>

<CloneDialog bind:open={cloneOpen} />
<StashDialog bind:open={stashOpen} {repo} />
<FormDialog />
<RebaseDialog />
<QuickLaunch bind:open={quickOpen} {repo} onrun={(id) => runCommand(handlers, id)} />
<SignInDialog />
<CredentialDialog />
<UpdateDialog />

<style>
  .window {
    display: flex;
    height: 100%;
  }
  .main {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .content {
    flex: 1;
    min-height: 0;
    overflow: hidden;
  }
  .warning {
    flex: none;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 6px 12px;
    font-size: 12px;
    background: color-mix(in srgb, var(--status-conflict) 18%, var(--bg));
    border-bottom: 1px solid var(--border);
    user-select: text;
    -webkit-user-select: text;
  }
</style>
