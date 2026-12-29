<script lang="ts">
  // The File Tree tab: every file at the commit, and the selected file's content.
  import { writeText } from '../clipboard';
  import * as ipc from '../ipc';
  import { openTool } from '../tools/windows';
  import { popup } from '../ui/menu';
  import FileList from '../files/FileList.svelte';
  import ViewToggle from '../files/ViewToggle.svelte';
  import { panes, setPane } from '../ui/panes.svelte';
  import Splitter from '../ui/Splitter.svelte';
  import BlobView from './BlobView.svelte';

  /** `label` names the commit. `reveal` selects that file (from Quick Launch); `revealed` is called once it has. */
  let { repoId, oid, label = null, reveal = null, revealed }: { repoId: number; oid: string; label?: string | null; reveal?: string | null; revealed?: () => void } = $props();

  $effect(() => {
    if (!reveal) return;
    selected = reveal;
    filter = '';
    revealed?.();
  });

  function menu(path: string) {
    selected = path;
    const fail = () => {};
    void popup([
      { label: 'Blame', action: () => void openTool({ tool: 'blame', repoId, path, rev: oid }).catch(fail) },
      { label: 'File History', action: () => void openTool({ tool: 'history', repoId, path }).catch(fail) },
      'separator',
      { label: 'Copy Path', action: () => void writeText(path) },
    ]);
  }

  let files = $state<string[]>([]);
  let error = $state<string | null>(null);
  let selected = $state<string | null>(null);
  let filter = $state('');
  let mode = $state<'tree' | 'list'>('tree');

  $effect(() => {
    let stale = false;
    error = null;
    ipc
      .repoTree(repoId, oid)
      .then((f) => {
        if (stale) return;
        files = f;
        if (selected && !f.includes(selected)) selected = null;
      })
      .catch((e) => !stale && (error = String(e)));
    return () => (stale = true);
  });

  const shown = $derived.by(() => {
    const q = filter.trim().toLowerCase();
    return q ? files.filter((f) => f.toLowerCase().includes(q)) : files;
  });
</script>

<div class="tree">
  <div class="side" style:width="{panes.fileList}px">
    {#if label}<div class="where" title="The files at this commit">{label}</div>{/if}
    <div class="side-head">
      <input type="search" placeholder="Filter files" bind:value={filter} />
      <ViewToggle bind:mode />
    </div>
    <div class="side-list">
      {#if error}
        <p class="error">{error}</p>
      {:else}
        <!-- Filtering shows matches as a list: a tree of scattered matches is hard to scan. -->
        <FileList
          items={shown}
          pathOf={(p: string) => p}
          {selected}
          onselect={(p: string) => (selected = p)}
          oncontext={(p: string) => menu(p)}
          mode={filter.trim() ? 'list' : mode}
          collapsed
        />
      {/if}
    </div>
  </div>
  <Splitter axis="x" size={panes.fileList} min={160} max={700} onchange={(s) => setPane('fileList', s)} />
  <div class="preview">
    {#if selected}
      <BlobView {repoId} {oid} path={selected} />
    {:else}
      <p class="hint">{files.length.toLocaleString()} files. Select one to see its content.</p>
    {/if}
  </div>
</div>

<style>
  .tree {
    height: 100%;
    display: flex;
  }
  .side {
    flex: none;
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .side-head {
    flex: none;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 8px 8px 4px;
  }
  .side-head input {
    flex: 1;
    min-width: 0;
    height: 24px;
  }
  .where {
    flex: none;
    padding: 10px 12px 2px;
    font-size: 12px;
    color: var(--fg-muted);
  }
  .side-list {
    flex: 1;
    overflow: auto;
  }
  .preview {
    flex: 1;
    min-width: 0;
  }
  .hint {
    margin: 24px;
    text-align: center;
    color: var(--fg-muted);
  }
  .error {
    padding: 12px;
    color: var(--danger);
  }
</style>
