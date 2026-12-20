<script lang="ts">
  // The frame of a secondary window (diff, blame, history, resolver, Preferences): follows
  // the app's theme, text size and settings changed in other windows; closes on Escape.
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { onMount, type Snippet } from 'svelte';
  import { settings } from '../settings.svelte';
  import { followOtherWindows } from '../windowSync';
  import { applyFontSize, applyTheme, systemQuery } from '../theme';

  let { children, escape = true }: { children: Snippet; escape?: boolean } = $props();
  let systemDark = $state(false);

  $effect(() => applyTheme(settings.current.appearance.theme, systemDark));
  $effect(() => applyFontSize(settings.current.appearance.font_size));

  onMount(() => {
    void settings.load().catch(() => {});
    const stopSync = followOtherWindows();
    const query = systemQuery();
    systemDark = query.matches;
    const onSystem = (e: MediaQueryListEvent) => (systemDark = e.matches);
    query.addEventListener('change', onSystem);
    return () => {
      query.removeEventListener('change', onSystem);
      stopSync();
    };
  });

  function keydown(e: KeyboardEvent) {
    if (escape && e.key === 'Escape' && !e.defaultPrevented && !document.querySelector('dialog[open]')) {
      void getCurrentWindow().close();
    }
  }
</script>

<svelte:window onkeydown={keydown} />

<div class="frame">{@render children()}</div>

<style>
  .frame {
    height: 100%;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
</style>
