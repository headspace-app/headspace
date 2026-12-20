<script lang="ts">
  // Repository Manager sidebar: Services (signed-in accounts), Repositories (the user's
  // list, in folders) and Recent. Click shows a repository's summary; double-click opens it.
  import { ChevronDown, ChevronRight, CircleUserRound, Clock, Folder, GitBranch, Plus } from '@lucide/svelte';
  import { SvelteSet } from 'svelte/reactivity';
  import { accounts } from '../accounts/accounts.svelte';
  import { workspace } from '../workspace.svelte';
  import { addMenu, baseName, folderMenu, repoMenu } from './actions';
  import { tree, type FolderNode } from './library';

  $effect(() => {
    if (!accounts.loaded) void accounts.refresh().catch(() => {});
  });

  const closed = new SvelteSet<number>();
  const sections = new SvelteSet<string>();
  const t = $derived(tree(workspace.library));

  function plusMenu(e: MouseEvent) {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    addMenu({ x: r.left, y: r.bottom + 4 });
  }

  const toggleFolder = (id: number) => (closed.has(id) ? closed.delete(id) : closed.add(id));
  const toggleSection = (name: string) => (sections.has(name) ? sections.delete(name) : sections.add(name));
</script>

{#snippet repoRow(path: string, depth: number, inLibrary: boolean)}
  <button
    class="row"
    class:on={workspace.selected === path}
    style:padding-left="{12 + depth * 14}px"
    title={path}
    onclick={() => (workspace.selected = path)}
    ondblclick={() => void workspace.openRepository(path)}
    oncontextmenu={(e) => {
      e.preventDefault();
      repoMenu(path, inLibrary);
    }}
  >
    {#if inLibrary}<GitBranch size={14} strokeWidth={1.6} />{:else}<Clock size={14} strokeWidth={1.6} />{/if}
    <span class="name">{baseName(path)}</span>
  </button>
{/snippet}

{#snippet folderRows(node: FolderNode, depth: number)}
  {@const open = !closed.has(node.folder.id)}
  <button
    class="row folder"
    style:padding-left="{4 + depth * 14}px"
    aria-expanded={open}
    onclick={() => toggleFolder(node.folder.id)}
    oncontextmenu={(e) => {
      e.preventDefault();
      folderMenu(node.folder.id);
    }}
  >
    {#if open}<ChevronDown size={12} />{:else}<ChevronRight size={12} />{/if}
    <Folder size={14} strokeWidth={1.6} />
    <span class="name">{node.folder.name}</span>
    <span class="count">{node.repos.length || ''}</span>
  </button>
  {#if open}
    {#each node.folders as child (child.folder.id)}{@render folderRows(child, depth + 1)}{/each}
    {#each node.repos as r (r.path)}{@render repoRow(r.path, depth + 1, true)}{/each}
  {/if}
{/snippet}

<section>
  <h3>
    <button class="head" onclick={() => toggleSection('services')} aria-expanded={!sections.has('services')}>
      {#if sections.has('services')}<ChevronRight size={12} />{:else}<ChevronDown size={12} />{/if} Services
    </button>
  </h3>
  {#if !sections.has('services')}
    {#each accounts.list as a (a.id)}
      <div class="row static" title="{a.login} on {a.host}"><CircleUserRound size={14} strokeWidth={1.6} /> <span class="name">{a.login}</span><span class="host">{a.host}</span></div>
    {/each}
    <button class="row action" onclick={() => (accounts.signIn = { host: 'github.com' })}><Plus size={14} strokeWidth={1.6} /> {accounts.list.length ? 'Add Account…' : 'Sign In to GitHub…'}</button>
  {/if}
</section>

<section>
  <h3>
    <button class="head" onclick={() => toggleSection('repos')} aria-expanded={!sections.has('repos')}>
      {#if sections.has('repos')}<ChevronRight size={12} />{:else}<ChevronDown size={12} />{/if} Repositories
    </button>
    <button class="add" title="Add Repositories" aria-label="Add Repositories" onclick={plusMenu}><Plus size={13} /></button>
  </h3>
  {#if !sections.has('repos')}
    {#each t.folders as node (node.folder.id)}{@render folderRows(node, 0)}{/each}
    {#each t.repos as r (r.path)}{@render repoRow(r.path, 0, true)}{/each}
    {#if !t.folders.length && !t.repos.length}
      <div class="empty">Add repositories with <b>+</b>, or scan a folder for them.</div>
    {/if}
  {/if}
</section>

<section>
  <h3>
    <button class="head" onclick={() => toggleSection('recent')} aria-expanded={!sections.has('recent')}>
      {#if sections.has('recent')}<ChevronRight size={12} />{:else}<ChevronDown size={12} />{/if} Recent
    </button>
  </h3>
  {#if !sections.has('recent')}
    {#each workspace.recent as path (path)}{@render repoRow(path, 0, false)}{:else}<div class="empty">No recent repositories</div>{/each}
  {/if}
</section>

<style>
  section {
    margin-bottom: 8px;
  }
  h3 {
    display: flex;
    align-items: center;
    margin: 0;
    height: var(--row-height);
  }
  .head {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 4px;
    height: 100%;
    padding: 0;
    font: inherit;
    font-size: 13px;
    font-weight: 600;
    color: var(--fg-muted);
    text-align: left;
    background: none;
    border: none;
  }
  .add {
    display: flex;
    padding: 3px;
    color: var(--fg-muted);
    background: none;
    border: none;
    border-radius: 4px;
  }
  .add:hover {
    color: var(--fg);
    background: var(--bg-hover);
  }
  .row {
    display: flex;
    align-items: center;
    gap: 7px;
    width: 100%;
    height: var(--row-height);
    padding: 0 8px 0 12px;
    font: inherit;
    color: var(--fg);
    text-align: left;
    background: none;
    border: none;
    border-radius: 6px;
  }
  .row:not(.static):hover {
    background: var(--bg-hover);
  }
  .row.on {
    color: var(--selection-fg);
    background: var(--selection);
  }
  .row.on:hover {
    background: var(--selection);
  }
  .folder {
    gap: 5px;
  }
  .name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .count,
  .host {
    margin-left: auto;
    font-size: 11.5px;
    color: var(--fg-faint);
  }
  .action {
    color: var(--fg-muted);
  }
  .action:hover {
    color: var(--fg);
  }
  .empty {
    padding: 2px 12px 4px 20px;
    font-size: 12px;
    color: var(--fg-muted);
  }
</style>
