<script lang="ts">
  import { onMount } from 'svelte';
  import { listen } from '@tauri-apps/api/event';
  import { runCommand, type CommandHandlers } from './lib/commands';
  import Sidebar from './lib/layout/Sidebar.svelte';
  import TabBar from './lib/layout/TabBar.svelte';
  import Toolbar from './lib/layout/Toolbar.svelte';
  import ManagerSidebar from './lib/manager/ManagerSidebar.svelte';
  import Welcome from './lib/manager/Welcome.svelte';
  import SettingsDialog from './lib/settings/SettingsDialog.svelte';
  import { settings } from './lib/settings.svelte';
  import { tabs } from './lib/tabs.svelte';
  import { applyTheme, systemQuery } from './lib/theme';

  let sidebarVisible = $state(true);
  let settingsOpen = $state(false);
  let systemDark = $state(false);

  const handlers: CommandHandlers = {
    'new-tab': () => tabs.openManager(),
    'close-tab': () => tabs.activeId !== null && tabs.close(tabs.activeId),
    'toggle-sidebar': () => (sidebarVisible = !sidebarVisible),
    settings: () => (settingsOpen = true),
  };

  $effect(() => applyTheme(settings.current.appearance.theme, systemDark));

  onMount(() => {
    tabs.openManager();
    void settings.load().catch((e) => (settings.warning = `Could not load settings: ${e}`));

    const query = systemQuery();
    systemDark = query.matches;
    const onSystem = (e: MediaQueryListEvent) => (systemDark = e.matches);
    query.addEventListener('change', onSystem);

    const unlistenMenu = listen<string>('menu', (e) => runCommand(handlers, e.payload));
    return () => {
      query.removeEventListener('change', onSystem);
      void unlistenMenu.then((f) => f());
    };
  });
</script>

<div class="window">
  {#if sidebarVisible}
    <Sidebar>
      {#if tabs.active?.kind === 'manager'}<ManagerSidebar />{/if}
    </Sidebar>
  {/if}
  <main class:no-sidebar={!sidebarVisible}>
    <Toolbar
      title="Welcome to Headspace!"
      subtitle="Open a repository to start"
      hasRepo={false}
      onQuickLaunch={() => runCommand(handlers, 'quick-launch')}
      onMenu={() => (settingsOpen = true)}
    />
    <TabBar {tabs} />
    {#if settings.warning}
      <div class="warning">
        {settings.warning}
        <button class="btn" onclick={() => (settings.warning = null)}>Dismiss</button>
      </div>
    {/if}
    <section class="content">
      {#if tabs.active?.kind === 'manager'}<Welcome />{/if}
    </section>
  </main>
</div>

<SettingsDialog bind:open={settingsOpen} />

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
    overflow: auto;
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
  }
</style>
