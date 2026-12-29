<script lang="ts">
  // A repository tab's content: the view selected in the sidebar. History is the commit list
  // with the commit pane on its right or below it (a setting; always below when there isn't
  // room for both side by side).
  import { FolderTree } from '@lucide/svelte';
  import BranchesView from '../branches/BranchesView.svelte';
  import LocalChanges from '../changes/LocalChanges.svelte';
  import OperationBanner from '../changes/OperationBanner.svelte';
  import CommitList from '../commits/CommitList.svelte';
  import CommitPanel from '../commits/CommitPanel.svelte';
  import ContributorsView from '../contributors/ContributorsView.svelte';
  import FileTreeView from '../commits/FileTreeView.svelte';
  import PullsView from '../pulls/PullsView.svelte';
  import { shortSha } from '../format';
  import { settings } from '../settings.svelte';
  import { panes, setPane } from '../ui/panes.svelte';
  import Placeholder from '../ui/Placeholder.svelte';
  import Splitter from '../ui/Splitter.svelte';
  import type { RepoTab } from './repo.svelte';

  let { repo }: { repo: RepoTab } = $props();
  let height = $state(800);
  let width = $state(1000);

  const beside = $derived(settings.current.appearance.commit_details === 'right' && width >= 640);

  /** File Tree shows the selected commit, or HEAD when nothing is selected. */
  const treeOid = $derived(repo.selectedOid ?? repo.info.head.oid ?? null);
  const treeLabel = $derived(
    !treeOid ? null : treeOid === repo.info.head.oid ? `HEAD · ${shortSha(treeOid)}` : `Commit ${shortSha(treeOid)}`,
  );
</script>

<div class="view">
  {#if repo.operation}<OperationBanner {repo} />{/if}
  {#if repo.notice}
    <div class="notice" role="alert">
      <pre>{repo.notice}</pre>
      <button class="btn small" onclick={() => (repo.notice = null)}>Dismiss</button>
    </div>
  {/if}

  <div class="content">
    {#if repo.view === 'changes'}
      <LocalChanges {repo} />
    {:else if repo.view === 'commits'}
      <div class="repo" class:beside bind:clientHeight={height} bind:clientWidth={width}>
        {#if beside}
          <div class="list" style:width="{Math.min(panes.commitListWidth, width - 360)}px"><CommitList {repo} twoLines /></div>
          <Splitter axis="x" size={panes.commitListWidth} min={260} max={Math.max(280, width - 360)} onchange={(s) => setPane('commitListWidth', s)} />
          <div class="details"><CommitPanel {repo} stacked /></div>
        {:else}
          <div class="list" style:height="{Math.min(panes.commitList, height - 160)}px"><CommitList {repo} /></div>
          <Splitter axis="y" size={panes.commitList} min={100} max={Math.max(140, height - 160)} onchange={(s) => setPane('commitList', s)} />
          <div class="details"><CommitPanel {repo} /></div>
        {/if}
      </div>
    {:else if repo.view === 'tree'}
      {#if treeOid}
        <FileTreeView label={treeLabel} repoId={repo.id} oid={treeOid} reveal={repo.revealFile} revealed={() => (repo.revealFile = null)} />
      {:else}
        <Placeholder icon={FolderTree} title="No files yet" text="This repository has no commits, so there is no file tree to show." />
      {/if}
    {:else if repo.view === 'branches'}
      <BranchesView {repo} />
    {:else if repo.view === 'pulls'}
      <PullsView {repo} />
    {:else}
      <ContributorsView {repo} />
    {/if}
  </div>
</div>

<style>
  .view {
    height: 100%;
    display: flex;
    flex-direction: column;
  }
  .content {
    flex: 1;
    min-height: 0;
  }
  .notice {
    flex: none;
    display: flex;
    align-items: flex-start;
    gap: 12px;
    padding: 8px 12px;
    color: var(--danger);
    background: color-mix(in srgb, var(--danger) 10%, var(--bg));
    border-bottom: 1px solid var(--border);
  }
  .notice pre {
    flex: 1;
    margin: 0;
    max-height: 160px;
    overflow: auto;
    white-space: pre-wrap;
    font: 12px/1.5 var(--font-mono);
    user-select: text;
    -webkit-user-select: text;
  }
  .repo {
    height: 100%;
    display: flex;
    flex-direction: column;
  }
  .repo.beside {
    flex-direction: row;
  }
  .list {
    flex: none;
    min-height: 100px;
  }
  .details {
    flex: 1;
    min-width: 0;
    min-height: 0;
  }
</style>
