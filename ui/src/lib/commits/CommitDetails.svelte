<script lang="ts">
  // The pane under the commit list: Commit, Changes and File Tree tabs.
  import type { RepoTab } from '../repo/repo.svelte';
  import ChangesView from './ChangesView.svelte';
  import CommitInfo from './CommitInfo.svelte';
  import FileTreeView from './FileTreeView.svelte';

  type DetailsTab = 'commit' | 'changes' | 'tree';

  let { repo }: { repo: RepoTab } = $props();
  let tab = $state<DetailsTab>('commit');
  let changesPath = $state<string | null>(null);

  const tabs: { id: DetailsTab; label: string }[] = [
    { id: 'commit', label: 'Commit' },
    { id: 'changes', label: 'Changes' },
    { id: 'tree', label: 'File Tree' },
  ];

  function openInChanges(path: string) {
    changesPath = path;
    tab = 'changes';
  }
</script>

<div class="details">
  <nav>
    {#each tabs as t (t.id)}
      <button class:on={tab === t.id} onclick={() => (tab = t.id)}>{t.label}</button>
    {/each}
  </nav>
  <div class="content" class:scroll={tab === 'commit'}>
    {#if repo.detailsError}
      <p class="note error">{repo.detailsError}</p>
    {:else if !repo.details}
      <p class="note">{repo.count === 0 ? '' : 'Select a commit.'}</p>
    {:else if tab === 'commit'}
      <CommitInfo {repo} details={repo.details} onopenfile={openInChanges} />
    {:else if tab === 'changes'}
      <ChangesView {repo} details={repo.details} bind:selectedPath={changesPath} />
    {:else}
      <FileTreeView repoId={repo.id} oid={repo.details.oid} />
    {/if}
  </div>
</div>

<style>
  .details {
    height: 100%;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  nav {
    flex: none;
    display: flex;
    gap: 6px;
    padding: 6px 12px;
    border-bottom: 1px solid var(--border);
  }
  nav button {
    padding: 3px 14px;
    font: inherit;
    color: var(--fg-muted);
    background: none;
    border: none;
    border-radius: 6px;
  }
  nav button:hover {
    color: var(--fg);
  }
  nav button.on {
    color: var(--fg);
    background: var(--bg-active);
  }
  .content {
    flex: 1;
    min-height: 0;
  }
  .content.scroll {
    overflow: auto;
  }
  .note {
    margin: 24px;
    text-align: center;
    color: var(--fg-muted);
  }
  .error {
    color: var(--danger);
  }
</style>
