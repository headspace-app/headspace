<script lang="ts">
  // A repository tab's content: the commit list over the commit details, or Local Changes.
  import LocalChanges from '../changes/LocalChanges.svelte';
  import CommitDetails from '../commits/CommitDetails.svelte';
  import CommitList from '../commits/CommitList.svelte';
  import { panes, setPane } from '../ui/panes.svelte';
  import Splitter from '../ui/Splitter.svelte';
  import type { RepoTab } from './repo.svelte';

  let { repo }: { repo: RepoTab } = $props();
  let height = $state(800);
</script>

<div class="view">
  {#if repo.notice}
    <div class="notice" role="alert">
      <pre>{repo.notice}</pre>
      <button class="btn small" onclick={() => (repo.notice = null)}>Dismiss</button>
    </div>
  {/if}
  <div class="content">
    {#if repo.view === 'changes'}
      <LocalChanges {repo} />
    {:else}
      <div class="repo" bind:clientHeight={height}>
        <div class="list" style:height="{Math.min(panes.commitList, height - 120)}px"><CommitList {repo} /></div>
        <Splitter axis="y" size={panes.commitList} min={84} max={Math.max(120, height - 120)} onchange={(s) => setPane('commitList', s)} />
        <div class="details"><CommitDetails {repo} /></div>
      </div>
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
  .list {
    flex: none;
    min-height: 84px;
  }
  .details {
    flex: 1;
    min-height: 0;
  }
</style>
