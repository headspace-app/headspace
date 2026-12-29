<script lang="ts">
  // The commit's details. Under the commit list: commit info and changed files on the left,
  // the selected file's diff on the right. Beside it (`stacked`): the info over the diff.
  import DiffView from '../diff/DiffView.svelte';
  import type { RepoTab } from '../repo/repo.svelte';
  import { panes, setPane } from '../ui/panes.svelte';
  import Splitter from '../ui/Splitter.svelte';
  import CommitInfo from './CommitInfo.svelte';

  let { repo, stacked = false }: { repo: RepoTab; stacked?: boolean } = $props();

  let width = $state(1000);
  let height = $state(700);
  const maxInfo = $derived(Math.max(160, height - 160));
  let picked = $state<string | null>(null);

  const details = $derived(repo.details);
  // Keep the picked file across commits when it changed there too; otherwise show the first.
  const file = $derived(details ? (details.files.find((f) => f.path === picked) ?? details.files[0] ?? null) : null);
</script>

<div class="panel" class:stacked bind:clientWidth={width} bind:clientHeight={height}>
  {#if repo.detailsError}
    <p class="note error">{repo.detailsError}</p>
  {:else if !details}
    <p class="note">{repo.count === 0 ? '' : 'Select a commit.'}</p>
  {:else}
    <div class="info" style:width={stacked ? null : `${Math.min(panes.commitInfo, width - 240)}px`} style:height={stacked ? `${Math.min(panes.commitInfoHeight, maxInfo)}px` : null}>
      <CommitInfo {repo} {details} selected={file?.path ?? null} onselect={(p) => (picked = p)} />
    </div>
    {#if stacked}
      <Splitter axis="y" size={panes.commitInfoHeight} min={140} max={maxInfo} onchange={(s) => setPane('commitInfoHeight', s)} />
    {:else}
      <Splitter axis="x" size={panes.commitInfo} min={260} max={Math.max(300, width - 240)} onchange={(s) => setPane('commitInfo', s)} />
    {/if}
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
  .panel.stacked {
    flex-direction: column;
  }
  .info {
    flex: none;
    min-width: 0;
  }
  .diff {
    flex: 1;
    min-width: 0;
    min-height: 0;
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
