<script lang="ts">
  // The title bar: repository tabs to the right of the traffic lights (macOS), or between the
  // app menu button and the window buttons (Windows and Linux); `+` opens a Repository
  // Manager tab. Empty space drags the window, and double-clicking it maximizes. The
  // workspace button on the right switches between sets of tabs.
  import { ChevronDown, Database, GitBranch, Layers, LayoutGrid, Menu, Plus, X } from '@lucide/svelte';
  import { workspaceMenu } from '../manager/workspaces';
  import { workspace } from '../workspace.svelte';
  import { withShortcut } from '../accelerator';
  import { acceleratorOf } from '../commands';
  import { isMac } from '../platform';
  import { tabTitle, type Tab, type Tabs } from '../tabs.svelte';
  import WindowControls from './WindowControls.svelte';

  let {
    tabs,
    onclose,
    onchange,
    onmenu,
  }: { tabs: Tabs; onclose: (id: number) => void; onchange: () => void; onmenu?: (at: { x: number; y: number }) => void } =
    $props();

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

<nav class="titlebar" class:mac={isMac} data-tauri-drag-region>
  {#if !isMac}
    <button
      class="app-menu"
      title="Menu"
      aria-label="Menu"
      onclick={(e) => {
        const r = e.currentTarget.getBoundingClientRect();
        onmenu?.({ x: r.left, y: r.bottom });
      }}><Menu size={16} strokeWidth={1.7} /></button
    >
  {/if}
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
          title={withShortcut('Close Tab', acceleratorOf('close-tab'))}
          aria-label="Close {tabTitle(tab)}"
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
      title={withShortcut('New Tab', acceleratorOf('new-tab'))}
      onclick={() => {
        tabs.openManager();
        onchange();
      }}><Plus size={15} /></button
    >
  </div>
  <button
    class="workspace"
    title="Workspace: {workspace.currentName}"
    aria-label="Workspace: {workspace.currentName}"
    disabled={workspace.switching}
    onclick={(e) => {
      const r = e.currentTarget.getBoundingClientRect();
      workspaceMenu({ x: r.left, y: r.bottom });
    }}><Layers size={13} strokeWidth={1.8} /><span>{workspace.currentName}</span><ChevronDown size={11} /></button
  >
  {#if !isMac}<WindowControls />{/if}
</nav>

<style>
  .titlebar {
    flex: none;
    display: flex;
    align-items: stretch;
    height: 38px;
    background: var(--bg-titlebar);
    border-bottom: 1px solid var(--border);
    box-sizing: border-box;
  }
  /* Room for the traffic lights. */
  .titlebar.mac {
    padding-left: 80px;
  }
  .app-menu {
    flex: none;
    width: 42px;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--fg-muted);
    background: none;
    border: none;
    border-radius: 0;
  }
  .workspace {
    flex: none;
    display: flex;
    align-items: center;
    gap: 5px;
    max-width: 180px;
    margin: 6px 8px 6px 4px;
    padding: 0 8px;
    font: inherit;
    font-size: 12px;
    color: var(--fg-muted);
    background: none;
    border: 1px solid transparent;
    border-radius: 6px;
  }
  .workspace span {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .workspace:hover:not(:disabled) {
    color: var(--fg);
    background: var(--bg-hover);
    border-color: var(--border);
  }
  .app-menu:hover {
    color: var(--fg);
    background: var(--bg-hover);
  }
  .tabs {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: stretch;
  }
  /* Many tabs shrink down to their icon (and close button on hover), so none slides under
     the workspace button or the window controls; the active one keeps room for its name. */
  .tab {
    position: relative;
    flex: 0 1 240px;
    min-width: 40px;
    overflow: hidden;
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
    flex-shrink: 0.2;
    min-width: 120px;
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
