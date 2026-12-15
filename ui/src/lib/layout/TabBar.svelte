<script lang="ts">
  // Equal-width tabs under the toolbar; `+` opens a Repository Manager tab.
  import { Plus, X } from '@lucide/svelte';
  import type { Tabs } from '../tabs.svelte';

  let { tabs }: { tabs: Tabs } = $props();
</script>

<nav class="tabbar">
  {#each tabs.list as tab (tab.id)}
    <div
      class="tab"
      class:active={tab.id === tabs.activeId}
      role="tab"
      tabindex="0"
      aria-selected={tab.id === tabs.activeId}
      onclick={() => tabs.activate(tab.id)}
      onkeydown={(e) => e.key === 'Enter' && tabs.activate(tab.id)}
      onauxclick={(e) => e.button === 1 && tabs.close(tab.id)}
    >
      <button
        class="close"
        title="Close Tab (⌘W)"
        onclick={(e) => {
          e.stopPropagation();
          tabs.close(tab.id);
        }}><X size={12} /></button
      >
      <span class="title">{tab.title}</span>
    </div>
  {/each}
  <button class="add" title="New Tab (⌘T)" onclick={() => tabs.openManager()}><Plus size={15} /></button>
</nav>

<style>
  .tabbar {
    display: flex;
    height: 28px;
    background: var(--bg-tab);
    border-bottom: 1px solid var(--border);
  }
  .tab {
    position: relative;
    flex: 1 1 0;
    min-width: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 12px;
    color: var(--fg-muted);
    border-right: 1px solid var(--border);
  }
  .tab:hover {
    background: var(--bg-hover);
  }
  .tab.active {
    color: var(--fg);
    background: var(--bg-tab-active);
  }
  .title {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
    padding: 0 24px;
  }
  .close {
    position: absolute;
    left: 6px;
    display: none;
    padding: 2px;
    color: var(--fg-muted);
    background: none;
    border: none;
    border-radius: 4px;
  }
  .tab:hover .close {
    display: flex;
  }
  .close:hover {
    background: var(--bg-active);
  }
  .add {
    width: 32px;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--fg-muted);
    background: none;
    border: none;
  }
  .add:hover {
    background: var(--bg-hover);
  }
</style>
