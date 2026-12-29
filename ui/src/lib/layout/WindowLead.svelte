<script lang="ts">
  // The start of the window's top row: room for the traffic lights (macOS) or the app menu
  // button (Windows and Linux), and the button that shows or hides the sidebar. It sits over
  // the sidebar, or at the start of the toolbar while the sidebar is hidden.
  import { Menu, PanelLeft } from '@lucide/svelte';
  import { withShortcut } from '../accelerator';
  import { acceleratorOf } from '../commands';
  import { isMac } from '../platform';

  interface Props {
    sidebarVisible: boolean;
    ontoggle: () => void;
    onmenu: (at: { x: number; y: number }) => void;
  }
  let { sidebarVisible, ontoggle, onmenu }: Props = $props();
  const label = $derived(sidebarVisible ? 'Hide Sidebar' : 'Show Sidebar');
</script>

{#if isMac}
  <span class="lights" data-tauri-drag-region></span>
{:else}
  <button
    class="tool"
    title="Menu"
    aria-label="Menu"
    onclick={(e) => {
      const r = e.currentTarget.getBoundingClientRect();
      onmenu({ x: r.left, y: r.bottom });
    }}><Menu size={16} strokeWidth={1.7} /></button
  >
{/if}
<button class="tool" class:end={sidebarVisible} title={withShortcut(label, acceleratorOf('toggle-sidebar'))} aria-label={label} aria-pressed={sidebarVisible} onclick={ontoggle}
  ><PanelLeft size={17} strokeWidth={1.7} /></button
>

<style>
  .lights {
    flex: none;
    align-self: stretch;
    width: 66px;
  }
  .end {
    margin-inline-start: auto;
  }
</style>
