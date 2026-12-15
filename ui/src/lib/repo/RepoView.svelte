<script lang="ts">
  // A repository tab's content: the commit list over the commit details, or Local Changes.
  import CommitDetails from '../commits/CommitDetails.svelte';
  import CommitList from '../commits/CommitList.svelte';
  import { panes, setPane } from '../ui/panes.svelte';
  import Splitter from '../ui/Splitter.svelte';
  import type { RepoTab } from './repo.svelte';

  let { repo }: { repo: RepoTab } = $props();
  let height = $state(800);
</script>

{#if repo.view === 'changes'}
  <div class="local">
    <h2>{repo.changeCount ? `${repo.changeCount.toLocaleString()} changed ${repo.changeCount === 1 ? 'file' : 'files'}` : 'No local changes'}</h2>
    <p>Staging and committing arrive in the next build.</p>
  </div>
{:else}
  <div class="repo" bind:clientHeight={height}>
    <div class="list" style:height="{Math.min(panes.commitList, height - 120)}px"><CommitList {repo} /></div>
    <Splitter axis="y" size={panes.commitList} min={84} max={Math.max(120, height - 120)} onchange={(s) => setPane('commitList', s)} />
    <div class="details"><CommitDetails {repo} /></div>
  </div>
{/if}

<style>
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
  .local {
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    color: var(--fg-muted);
  }
  .local h2 {
    margin: 0 0 6px;
    font-size: 17px;
    font-weight: 600;
    color: var(--fg);
  }
  .local p {
    margin: 0;
  }
</style>
