<script lang="ts">
  // Main toolbar: icon-above-label buttons around a central status box (repo, branch,
  // ahead/behind, progress). Repository actions stay disabled until a repository tab is open.
  import {
    Archive,
    ArrowDownToLine,
    ArrowUpFromLine,
    ChevronDown,
    Command,
    Ellipsis,
    GitBranchPlus,
    RefreshCw,
    SquareArrowOutUpRight,
  } from '@lucide/svelte';

  interface Props {
    /** Title line of the status box. */
    title: string;
    /** Second line of the status box. */
    subtitle: string;
    hasRepo: boolean;
    onQuickLaunch: () => void;
    onMenu: () => void;
  }
  let { title, subtitle, hasRepo, onQuickLaunch, onMenu }: Props = $props();
</script>

<header class="toolbar" data-tauri-drag-region>
  <div class="group" data-tauri-drag-region>
    <button class="tool" onclick={onQuickLaunch} title="Quick Launch (⌘P)">
      <Command size={18} strokeWidth={1.6} /><span>Quick Launch</span>
    </button>
    <button class="tool" disabled={!hasRepo} title="Fetch">
      <RefreshCw size={18} strokeWidth={1.6} /><span>Fetch</span>
    </button>
    <button class="tool" disabled={!hasRepo} title="Pull">
      <ArrowDownToLine size={18} strokeWidth={1.6} /><span>Pull</span>
    </button>
    <button class="tool" disabled={!hasRepo} title="Push">
      <ArrowUpFromLine size={18} strokeWidth={1.6} /><span>Push</span>
    </button>
    <button class="tool" disabled={!hasRepo} title="Stash">
      <span class="with-menu"><Archive size={18} strokeWidth={1.6} /><ChevronDown size={11} /></span>
      <span>Stash</span>
    </button>
  </div>

  <div class="status" data-tauri-drag-region>
    <div class="status-title" data-tauri-drag-region>{title}</div>
    <div class="status-sub" data-tauri-drag-region>{subtitle}</div>
  </div>

  <div class="group" data-tauri-drag-region>
    <button class="tool" disabled={!hasRepo} title="New Branch">
      <GitBranchPlus size={18} strokeWidth={1.6} /><span>New Branch</span>
    </button>
  </div>

  <div class="spacer" data-tauri-drag-region></div>

  <div class="group" data-tauri-drag-region>
    <button class="tool" disabled={!hasRepo} title="Open in Finder, Terminal or an editor">
      <SquareArrowOutUpRight size={18} strokeWidth={1.6} /><span>Open in</span>
    </button>
    <button class="tool" onclick={onMenu} title="More">
      <Ellipsis size={18} strokeWidth={1.6} /><span>More</span>
    </button>
  </div>
</header>

<style>
  .toolbar {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 64px;
    padding: 0 12px;
    background: var(--bg-toolbar);
    border-bottom: 1px solid var(--border);
    box-sizing: border-box;
  }
  .group {
    display: flex;
    align-items: center;
    gap: 2px;
  }
  .spacer {
    flex: 1;
    align-self: stretch;
  }
  .tool {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 3px;
    min-width: 52px;
    padding: 5px 8px 4px;
    font: inherit;
    font-size: 11px;
    color: var(--fg-muted);
    background: none;
    border: none;
    border-radius: 6px;
  }
  .tool :global(svg) {
    color: var(--fg);
  }
  .tool:hover:not(:disabled) {
    background: var(--bg-hover);
  }
  .tool:active:not(:disabled) {
    background: var(--bg-active);
  }
  .tool:disabled {
    opacity: 0.4;
  }
  .with-menu {
    display: flex;
    align-items: center;
    gap: 1px;
  }
  .status {
    flex: 0 1 420px;
    min-width: 180px;
    height: 46px;
    margin: 0 8px;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    background: var(--bg-status);
    border-radius: 6px;
    overflow: hidden;
  }
  .status-title {
    font-weight: 600;
  }
  .status-sub {
    font-size: 12px;
    color: var(--fg-muted);
  }
  .status-title,
  .status-sub {
    max-width: 95%;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
</style>
