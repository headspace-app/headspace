<script lang="ts">
  // A window showing one file's diff (opened from the diff viewer's "Open in New Window").
  import { onMount } from 'svelte';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import DiffView from './lib/diff/DiffView.svelte';
  import type { DiffWindowParams } from './lib/diff/window';
  import { settings } from './lib/settings.svelte';
  import { applyTheme, systemQuery } from './lib/theme';

  let { params }: { params: DiffWindowParams } = $props();
  let systemDark = $state(false);

  $effect(() => applyTheme(settings.current.appearance.theme, systemDark));

  onMount(() => {
    void settings.load().catch(() => {});
    const query = systemQuery();
    systemDark = query.matches;
    const onSystem = (e: MediaQueryListEvent) => (systemDark = e.matches);
    query.addEventListener('change', onSystem);
    return () => query.removeEventListener('change', onSystem);
  });

  function keydown(e: KeyboardEvent) {
    if (e.key === 'Escape') void getCurrentWindow().close();
  }
</script>

<svelte:window onkeydown={keydown} />

<div class="window">
  <DiffView repoId={params.repoId} oid={params.oid} file={params.file} detached />
</div>

<style>
  .window {
    height: 100%;
  }
</style>
