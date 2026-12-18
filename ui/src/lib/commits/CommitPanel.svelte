<script lang="ts">
  // The pane under the commit list: commit info and changed files on the left, the selected
  // file's diff on the right.
  import DiffView from '../diff/DiffView.svelte';
  import type { RepoTab } from '../repo/repo.svelte';
  import { panes, setPane } from '../ui/panes.svelte';
  import Splitter from '../ui/Splitter.svelte';
  import CommitInfo from './CommitInfo.svelte';

  let { repo }: { repo: RepoTab } = $props();

  let width = $state(1000);
  let picked = $state<string | null>(null);

  const details = $derived(repo.details);
  // Keep the picked file across commits when it changed there too; otherwise show the first.
  const file = $derived(details ? (details.files.find((f) => f.path === picked) ?? details.files[0] ?? null) : null);
</script>

<div class="panel" bind:clientWidth={width}>
  {#if repo.detailsError}
    <p class="note error">{repo.detailsError}</p>
  {:else if !details}
    <p class="note">{repo.count === 0 ? '' : 'Select a commit.'}</p>
  {:else}
    <div class="info" style:width="{Math.min(panes.commitInfo, width - 240)}px">
      <CommitInfo {repo} {details} selected={file?.path ?? null} onselect={(p) => (picked = p)} />
    </div>
    <Splitter axis="x" size={panes.commitInfo} min={260} max={Math.max(300, width - 240)} onchange={(s) => setPane('commitInfo', s)} />
    <div class="diff">
      {#if file}
        {#key details.oid}<DiffView target={{ kind: 'commit', repoId: repo.id, oid: details.oid }} {file} />{/key}
      {:else}
        <p class="note">No changes in this commit.</p>
      {/if}
    </div>
  {/if}
</div>

<style>
  .panel {
    height: 100%;
    display: flex;
    min-height: 0;
  }
  .info {
    flex: none;
    min-width: 0;
    background: var(--bg-sidebar);
  }
  .diff {
    flex: 1;
    min-width: 0;
  }
  .note {
    flex: 1;
    margin: 24px;
    text-align: center;
    color: var(--fg-muted);
  }
  .error {
    color: var(--danger);
  }
</style>
