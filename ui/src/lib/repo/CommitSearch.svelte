<script lang="ts">
  // Searches commits by subject, author name or email, or SHA. It sits at the end of the view
  // tabs row and filters only the commit list. Enter selects the next match (Shift+Enter the
  // previous one, switching to Commits if needed), Escape clears. ⌘F / Ctrl+F focuses it.
  import { Search, X } from '@lucide/svelte';
  import { withShortcut } from '../accelerator';
  import { acceleratorOf } from '../commands';
  import type { RepoTab } from './repo.svelte';

  let { repo }: { repo: RepoTab } = $props();
  let input = $state<HTMLInputElement>();

  // ⌘F asks once; the request waits if the field isn't shown yet (Local Changes hides it).
  $effect(() => {
    if (repo.searchFocus && input) {
      input.focus();
      input.select();
      repo.searchFocus = false;
    }
  });

  function onkeydown(e: KeyboardEvent) {
    if (e.key === 'Enter') {
      e.preventDefault();
      if (repo.view !== 'commits') repo.view = 'commits';
      void repo.gotoMatch(e.shiftKey);
    } else if (e.key === 'Escape' && repo.filter) {
      e.preventDefault();
      repo.clearFilter();
    }
  }

  function clear() {
    repo.clearFilter();
    input?.focus();
  }
</script>

<search class="search">
  <Search size={14} strokeWidth={1.8} aria-hidden="true" />
  <input
    bind:this={input}
    type="search"
    aria-label="Search commits"
    placeholder="Search commits"
    title={withShortcut('Search commits by subject, author or SHA (Enter: next match)', acceleratorOf('find'))}
    autocomplete="off"
    autocapitalize="none"
    spellcheck="false"
    bind:value={repo.filter}
    oninput={() => repo.searchCommits()}
    {onkeydown}
  />
  {#if repo.matches}<span class="count" title="Matching commits">{repo.matches.length.toLocaleString()}</span>{/if}
  {#if repo.filter}<button class="clear" title="Clear" aria-label="Clear search" onclick={clear}><X size={12} /></button>{/if}
</search>

<style>
  .search {
    flex: 0 1 300px;
    min-width: 160px;
    margin-left: auto;
    display: flex;
    align-items: center;
    gap: 6px;
    height: 30px;
    padding: 0 8px;
    color: var(--fg-muted);
    background: var(--bg-chip);
    border: 1px solid var(--border);
    border-radius: 7px;
    box-sizing: border-box;
  }
  .search:focus-within {
    border-color: var(--accent);
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--accent) 22%, transparent);
  }
  @media (forced-colors: active) {
    .search:focus-within {
      outline: 2px solid Highlight;
    }
  }
  input {
    flex: 1;
    min-width: 0;
    height: 100%;
    padding: 0;
    background: none;
    border: none;
    box-shadow: none;
  }
  input::-webkit-search-cancel-button {
    display: none;
  }
  .count {
    flex: none;
    padding: 0 5px;
    font-size: 11px;
    line-height: 16px;
    color: var(--fg-muted);
    background: var(--bg-active);
    border-radius: 8px;
    font-variant-numeric: tabular-nums;
  }
  .clear {
    display: flex;
    padding: 2px;
    color: var(--fg-muted);
    background: none;
    border: none;
    border-radius: 4px;
  }
  .clear:hover {
    background: var(--bg-active);
  }
</style>
