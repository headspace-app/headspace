<script lang="ts">
  // A repository tab's content: a row of view tabs (Commits, Branches, Pull Requests, File
  // Tree, Contributors) and the commit search over the view, or Local Changes alone (no tabs)
  // when the sidebar's Changes item is selected. Commits is the commit list over the commit
  // pane (info and diff side by side).
  import { FolderTree } from '@lucide/svelte';
  import BranchesView from '../branches/BranchesView.svelte';
  import CommitSearch from './CommitSearch.svelte';
  import LocalChanges from '../changes/LocalChanges.svelte';
  import OperationBanner from '../changes/OperationBanner.svelte';
  import CommitList from '../commits/CommitList.svelte';
  import CommitPanel from '../commits/CommitPanel.svelte';
  import ContributorsView from '../contributors/ContributorsView.svelte';
  import FileTreeView from '../commits/FileTreeView.svelte';
  import PullsView from '../pulls/PullsView.svelte';
  import { shortSha } from '../format';
  import { panes, setPane } from '../ui/panes.svelte';
  import Placeholder from '../ui/Placeholder.svelte';
  import Splitter from '../ui/Splitter.svelte';
  import type { RepoTab, RepoView } from './repo.svelte';

  let { repo }: { repo: RepoTab } = $props();
  let height = $state(800);

  const views: { id: RepoView; label: string }[] = [
    { id: 'commits', label: 'Commits' },
    { id: 'branches', label: 'Branches' },
    { id: 'pulls', label: 'Pull Requests' },
    { id: 'tree', label: 'File Tree' },
    { id: 'contributors', label: 'Contributors' },
  ];

  /** File Tree shows the selected commit, or HEAD when nothing is selected. */
  const treeOid = $derived(repo.selectedOid ?? repo.info.head.oid ?? null);
  const treeLabel = $derived(
    !treeOid ? null : treeOid === repo.info.head.oid ? `HEAD · ${shortSha(treeOid)}` : `Commit ${shortSha(treeOid)}`,
  );
</script>

<div class="view">
  <!-- Local Changes has the whole area to itself: no view tabs or commit search. -->
  {#if repo.view !== 'changes'}
    <nav class="views">
      <div class="segmented" role="tablist">
        {#each views as v (v.id)}
          <button role="tab" aria-selected={repo.view === v.id} class:on={repo.view === v.id} onclick={() => (repo.view = v.id)}>{v.label}</button>
        {/each}
      </div>
      {#if repo.view === 'tree' && treeLabel}<span class="where mono">{treeLabel}</span>{/if}
      <CommitSearch {repo} />
    </nav>
  {/if}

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
      <div class="repo" bind:clientHeight={height}>
        <div class="list" style:height="{Math.min(panes.commitList, height - 160)}px"><CommitList {repo} /></div>
        <Splitter axis="y" size={panes.commitList} min={100} max={Math.max(140, height - 160)} onchange={(s) => setPane('commitList', s)} />
        <div class="details"><CommitPanel {repo} /></div>
      </div>
    {:else if repo.view === 'tree'}
      {#if treeOid}
        <FileTreeView repoId={repo.id} oid={treeOid} reveal={repo.revealFile} revealed={() => (repo.revealFile = null)} />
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
  .views {
    flex: none;
    display: flex;
    align-items: center;
    gap: 12px;
    height: 42px;
    padding: 0 12px;
    border-bottom: 1px solid var(--border);
  }
  .segmented {
    display: flex;
    padding: 2px;
    background: var(--bg-chip);
    border: 1px solid var(--border);
    border-radius: 7px;
  }
  .segmented button {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 24px;
    padding: 0 12px;
    font: inherit;
    font-size: 12.5px;
    color: var(--fg-muted);
    background: none;
    border: none;
    border-radius: 5px;
  }
  .segmented button + button {
    box-shadow: -1px 0 0 var(--border);
  }
  .segmented button:hover {
    color: var(--fg);
  }
  .segmented button.on {
    color: var(--fg);
    background: var(--bg-active);
    box-shadow: none;
  }
  .segmented button.on + button {
    box-shadow: none;
  }
  .where {
    font-size: 12px;
    color: var(--fg-muted);
  }
  .mono {
    font-family: var(--font-mono);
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
  .list {
    flex: none;
    min-height: 100px;
  }
  .details {
    flex: 1;
    min-height: 0;
  }
</style>
