<script lang="ts">
  // The Changes tab: a one-line commit header, changed files on the left, diff on the right.
  import { shortDate, shortSha } from '../format';
  import type { CommitDetails, FileChange } from '../ipc';
  import DiffView from '../diff/DiffView.svelte';
  import FileList from '../files/FileList.svelte';
  import ViewToggle from '../files/ViewToggle.svelte';
  import type { RepoTab } from '../repo/repo.svelte';
  import Avatar from '../ui/Avatar.svelte';
  import { panes, setPane } from '../ui/panes.svelte';
  import Splitter from '../ui/Splitter.svelte';
  import StatusBadge from '../ui/StatusBadge.svelte';

  let { repo, details, selectedPath = $bindable() }: { repo: RepoTab; details: CommitDetails; selectedPath: string | null } =
    $props();

  let mode = $state<'tree' | 'list'>('tree');
  const selected = $derived(details.files.find((f) => f.path === selectedPath) ?? details.files[0] ?? null);
</script>

<div class="changes">
  <div class="head">
    <Avatar name={details.author.name} email={details.author.email} size={20} />
    <span>{details.author.name}</span>
    <span class="muted mono">{shortSha(details.oid)}</span>
    <span class="muted">{shortDate(details.author.time)}</span>
    <span class="subject">{details.summary}</span>
  </div>
  <div class="split">
    <div class="side" style:width="{panes.fileList}px">
      <div class="side-head"><ViewToggle bind:mode /></div>
      <div class="side-list">
        {#if details.files.length === 0}
          <p class="muted empty">No files changed.</p>
        {:else}
          <FileList
            items={details.files}
            pathOf={(f: FileChange) => f.path}
            selected={selected?.path ?? null}
            onselect={(f: FileChange) => (selectedPath = f.path)}
            {mode}
          >
            {#snippet badge(f: FileChange)}<StatusBadge status={f.status} />{/snippet}
          </FileList>
        {/if}
      </div>
    </div>
    <Splitter axis="x" size={panes.fileList} min={160} max={700} onchange={(s) => setPane('fileList', s)} />
    <div class="diff">
      {#if selected}
        {#key details.oid}<DiffView target={{ kind: 'commit', repoId: repo.id, oid: details.oid }} file={selected} />{/key}
      {/if}
    </div>
  </div>
</div>

<style>
  .changes {
    height: 100%;
    display: flex;
    flex-direction: column;
  }
  .head {
    flex: none;
    display: flex;
    align-items: center;
    gap: 10px;
    height: 34px;
    padding: 0 14px;
    border-bottom: 1px solid var(--border);
    white-space: nowrap;
  }
  .subject {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    font-weight: 600;
  }
  .muted {
    color: var(--fg-muted);
  }
  .mono {
    font-family: var(--font-mono);
    font-size: 12px;
  }
  .split {
    flex: 1;
    min-height: 0;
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
    justify-content: flex-end;
    padding: 3px 6px;
    border-bottom: 1px solid var(--border);
  }
  .side-list {
    flex: 1;
    overflow: auto;
  }
  .empty {
    padding: 12px;
  }
  .diff {
    flex: 1;
    min-width: 0;
  }
</style>
