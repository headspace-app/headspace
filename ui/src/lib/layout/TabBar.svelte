<script lang="ts">
  // The title bar: repository tabs to the right of the traffic lights; `+` opens a
  // Repository Manager tab. Empty space drags the window.
  import { Database, GitBranch, LayoutGrid, Plus, X } from '@lucide/svelte';
  import { tabTitle, type Tab, type Tabs } from '../tabs.svelte';

  let { tabs, onclose, onchange }: { tabs: Tabs; onclose: (id: number) => void; onchange: () => void } = $props();

  function activate(id: number) {
    tabs.activate(id);
    onchange();
  }

  function branchOf(tab: Tab): string | null {
    if (tab.kind !== 'repo') return null;
    const h = tab.repo.info.head;
    return h.detached ? (h.oid?.slice(0, 7) ?? null) : h.branch;
  }
</script>

<nav class="titlebar" data-tauri-drag-region>
  <div class="tabs" data-tauri-drag-region>
    {#each tabs.list as tab (tab.id)}
      {@const active = tab.id === tabs.activeId}
      {@const branch = branchOf(tab)}
      <div
        class="tab"
        class:active
        role="tab"
        tabindex="0"
        aria-selected={active}
        title={tab.kind === 'repo' ? tab.repo.info.path : undefined}
        onmousedown={(e) => e.button === 0 && activate(tab.id)}
        onkeydown={(e) => e.key === 'Enter' && activate(tab.id)}
        onauxclick={(e) => e.button === 1 && onclose(tab.id)}
      >
        {#if tab.kind === 'manager'}
          <LayoutGrid size={13} strokeWidth={1.8} />
        {:else if active}
          <Database size={13} strokeWidth={1.8} />
        {:else}
          <GitBranch size={13} strokeWidth={1.8} />
        {/if}
        <span class="title">{tabTitle(tab)}{#if branch}<span class="branch"> [{branch}]</span>{/if}</span>
        <button
          class="close"
          title="Close Tab (⌘W)"
          onmousedown={(e) => e.stopPropagation()}
          onclick={(e) => {
            e.stopPropagation();
            onclose(tab.id);
          }}><X size={12} /></button
        >
      </div>
    {/each}
    <button
      class="add"
      title="New Tab (⌘T)"
      onclick={() => {
        tabs.openManager();
        onchange();
      }}><Plus size={15} /></button
    >
  </div>
</nav>

<style>
  .titlebar {
    flex: none;
    display: flex;
    align-items: stretch;
    height: 38px;
    /* Room for the traffic lights. */
    padding-left: 80px;
    background: var(--bg-titlebar);
    border-bottom: 1px solid var(--border);
    box-sizing: border-box;
  }
  .tabs {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: stretch;
  }
  .tab {
    position: relative;
    flex: 0 1 240px;
    min-width: 90px;
    display: flex;
    align-items: center;
    gap: 7px;
    padding: 0 8px 0 12px;
    font-size: 12.5px;
    color: var(--fg-muted);
    border-left: 1px solid var(--border);
  }
  .tab:last-of-type {
    border-right: 1px solid var(--border);
  }
  .tab :global(svg) {
    flex: none;
  }
  .tab:hover {
    color: var(--fg);
    background: var(--bg-hover);
  }
  .tab.active {
    color: var(--fg);
    background: var(--bg-tab-active);
    /* Merge with the toolbar below. */
    margin-bottom: -1px;
  }
  .tab.active::before {
    content: '';
    position: absolute;
    left: 0;
    right: 0;
    top: 0;
    height: 2px;
    background: var(--accent);
  }
  .title {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .branch {
    color: var(--fg-muted);
  }
  .active .branch {
    color: inherit;
  }
  .close {
    flex: none;
    display: flex;
    padding: 2px;
    color: var(--fg-muted);
    background: none;
    border: none;
    border-radius: 4px;
    visibility: hidden;
  }
  .tab:hover .close,
  .tab.active .close {
    visibility: visible;
  }
  .close:hover {
    color: var(--fg);
    background: var(--bg-active);
  }
  .add {
    flex: none;
    width: 34px;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--fg-muted);
    background: none;
    border: none;
  }
  .add:hover {
    color: var(--fg);
    background: var(--bg-hover);
  }
</style>
