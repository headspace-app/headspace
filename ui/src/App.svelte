<script lang="ts">
  import { onMount } from 'svelte';
  import { listen } from '@tauri-apps/api/event';
  import { runCommand, type CommandHandlers } from './lib/commands';
  import type { RepoChanged } from './lib/ipc';
  import Sidebar from './lib/layout/Sidebar.svelte';
  import TabBar from './lib/layout/TabBar.svelte';
  import Toolbar from './lib/layout/Toolbar.svelte';
  import { chooseAndOpen } from './lib/manager/actions';
  import StashDialog from './lib/changes/StashDialog.svelte';
  import CloneDialog from './lib/manager/CloneDialog.svelte';
  import ManagerSidebar from './lib/manager/ManagerSidebar.svelte';
  import Welcome from './lib/manager/Welcome.svelte';
  import RepoSidebar from './lib/repo/RepoSidebar.svelte';
  import RepoView from './lib/repo/RepoView.svelte';
  import SettingsDialog from './lib/settings/SettingsDialog.svelte';
  import { settings } from './lib/settings.svelte';
  import { tabs } from './lib/tabs.svelte';
  import { applyTheme, systemQuery } from './lib/theme';
  import { panes, setPane } from './lib/ui/panes.svelte';
  import Splitter from './lib/ui/Splitter.svelte';
  import { workspace } from './lib/workspace.svelte';

  let sidebarVisible = $state(true);
  let settingsOpen = $state(false);
  let cloneOpen = $state(false);
  let stashOpen = $state(false);
  let systemDark = $state(false);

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
    settings: () => (settingsOpen = true),
  };

  const status = $derived.by(() => {
    if (!repo) return { title: 'Welcome to Headspace!', subtitle: 'Open a repository to start' };
    const h = repo.info.head;
    const where = h.unborn
      ? `${h.branch ?? 'main'} (no commits yet)`
      : h.detached
        ? `Detached at ${h.oid?.slice(0, 7)}`
        : (h.branch ?? '');
    const counts = [h.ahead ? `${h.ahead}↑` : '', h.behind ? `${h.behind}↓` : ''].filter(Boolean).join(' ');
    const state = repo.info.state !== 'clean' ? ` · ${repo.info.state} in progress` : '';
    return { title: repo.title, subtitle: `${where}${counts ? '  ' + counts : ''}${state}` };
  });

  $effect(() => applyTheme(settings.current.appearance.theme, systemDark));

  onMount(() => {
    void settings.load().catch((e) => (settings.warning = `Could not load settings: ${e}`));
    void workspace.restore();

    const query = systemQuery();
    systemDark = query.matches;
    const onSystem = (e: MediaQueryListEvent) => (systemDark = e.matches);
    query.addEventListener('change', onSystem);

    const unlistenMenu = listen<string>('menu', (e) => runCommand(handlers, e.payload));
    const unlistenRepo = listen<RepoChanged>('repo-changed', (e) => workspace.onRepoChanged(e.payload));
    return () => {
      query.removeEventListener('change', onSystem);
      void unlistenMenu.then((f) => f());
      void unlistenRepo.then((f) => f());
    };
  });
</script>

<div class="window">
  {#if sidebarVisible}
    <Sidebar width={panes.sidebar}>
      {#if repo}
        {#key repo}<RepoSidebar {repo} />{/key}
      {:else}
        <ManagerSidebar />
      {/if}
    </Sidebar>
    <Splitter axis="x" size={panes.sidebar} min={180} max={480} onchange={(s) => setPane('sidebar', s)} />
  {/if}
  <main class:no-sidebar={!sidebarVisible}>
    <Toolbar
      title={status.title}
      subtitle={status.subtitle}
      hasRepo={!!repo}
      onQuickLaunch={() => runCommand(handlers, 'quick-launch')}
      onMenu={() => (settingsOpen = true)}
      onStash={() => (stashOpen = true)}
    />
    <TabBar {tabs} onclose={(id) => workspace.closeTab(id)} onchange={() => workspace.persist()} />
    {#if settings.warning || workspace.message}
      <div class="warning">
        <span>{settings.warning ?? workspace.message}</span>
        <button
          class="btn"
          onclick={() => {
            if (settings.warning) settings.warning = null;
            else workspace.message = null;
          }}>Dismiss</button
        >
      </div>
    {/if}
    <section class="content">
      {#if repo}
        {#key repo}<RepoView {repo} />{/key}
      {:else}
        <Welcome onclone={() => (cloneOpen = true)} />
      {/if}
    </section>
  </main>
</div>

<SettingsDialog bind:open={settingsOpen} />
<CloneDialog bind:open={cloneOpen} />
<StashDialog bind:open={stashOpen} {repo} />

<style>
  .window {
    display: flex;
    height: 100%;
  }
  main {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  /* Keep the toolbar clear of the traffic lights when the sidebar is hidden. */
  main.no-sidebar :global(.toolbar) {
    padding-left: 84px;
  }
  .content {
    flex: 1;
    min-height: 0;
    overflow: hidden;
  }
  .warning {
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
