<script lang="ts">
  // Every local and remote branch: upstream, ahead/behind, last commit and age. Double-click
  // checks a branch out; right-click (or …) offers the rest, including showing its commits.
  // The toolbar search filters it.
  import { Check, Ellipsis, GitBranch, Plus, RefreshCw } from '@lucide/svelte';
  import { relativeTime, shortDate } from '../format';
  import type { RemoteBranch } from '../ipc';
  import PullIcon from '../pulls/PullIcon.svelte';
  import * as actions from '../repo/actions';
  import type { RepoTab } from '../repo/repo.svelte';
  import { branchRows, isStale, type BranchRow, type BranchSort } from './branches';

  let { repo }: { repo: RepoTab } = $props();

  const SORT_KEY = 'headspace.branchSort';
  let sort = $state<BranchSort>(localStorage.getItem(SORT_KEY) === 'name' ? 'name' : 'recent');
  $effect(() => localStorage.setItem(SORT_KEY, sort));

  const rows = $derived(branchRows(repo.refs, repo.filter, sort));
  let picked = $state<string | null>(null);

  const remoteBranch = (r: BranchRow): RemoteBranch => ({ name: r.remote!.name, fullName: r.remote!.fullName, oid: r.oid, last: r.last });

  function menu(r: BranchRow) {
    if (r.local) actions.branchMenu(repo, r.local);
    else if (r.remote) actions.remoteBranchMenu(repo, remoteBranch(r));
  }

  /** The branch's open pull request (by its upstream, or the remote branch itself). */
  const pullOf = (r: BranchRow) => repo.pullFor(r.local ? (r.local.upstreamGone ? null : r.local.upstream) : (r.remote?.fullName ?? null));

  function showPull(remote: string, number: number) {
    repo.pullToShow = { remote, number };
    repo.view = 'pulls';
  }

  function open(r: BranchRow) {
    if (r.local && !r.local.isHead) void actions.checkout(repo, r.local.name);
    else if (r.remote) void actions.checkoutRemote(repo, remoteBranch(r));
  }
</script>

{#snippet table(title: string, list: BranchRow[])}
  <h3>{title} <span class="count">{list.length.toLocaleString()}</span></h3>
  {#if list.length === 0}
    <p class="none">{repo.filter ? 'No matches' : 'None'}</p>
  {:else}
    <table>
      <thead>
        <tr><th>Branch</th><th>Tracking</th><th>Last commit</th><th>Author</th><th>Updated</th><th></th></tr>
      </thead>
      <tbody>
        {#each list as r (r.key)}
          <tr
            class:current={r.local?.isHead}
            class:picked={picked === r.key}
            title="Double-click to check out"
            onclick={() => (picked = r.key)}
            ondblclick={() => open(r)}
            oncontextmenu={(e) => {
              e.preventDefault();
              menu(r);
            }}
          >
            <td>
              <span class="name">
                {#if r.local?.isHead}<Check size={13} strokeWidth={2.4} class="check" />{:else}<GitBranch size={13} strokeWidth={1.7} />{/if}
                <span class="text">{r.name}</span>
                {#if isStale(r.last)}<span class="tag" title="No commits in over 90 days">stale</span>{/if}
                {#if pullOf(r)}
                  {@const p = pullOf(r)!}
                  <button
                    class="pr"
                    title="Pull request #{p.pull.number}: {p.pull.title}"
                    onclick={(e) => {
                      e.stopPropagation();
                      showPull(p.remote, p.pull.number);
                    }}
                    ondblclick={(e) => e.stopPropagation()}><PullIcon pull={p.pull} size={12} />#{p.pull.number}</button
                  >
                {/if}
              </span>
            </td>
            <td class="muted">
              {#if r.local?.upstream}
                <span class:gone={r.local.upstreamGone}>{r.local.upstream}</span>
                {#if r.local.ahead}<span class="ab">{r.local.ahead}↑</span>{/if}
                {#if r.local.behind}<span class="ab">{r.local.behind}↓</span>{/if}
                {#if r.local.upstreamGone}<span class="tag" title="The upstream branch was deleted on the remote">gone</span>{/if}
              {:else if r.local}—{/if}
            </td>
            <td title={r.last?.summary}>{r.last?.summary ?? ''}</td>
            <td class="muted">{r.last?.author ?? ''}</td>
            <td class="muted" title={r.last ? shortDate(r.last.time) : ''}>{r.last ? relativeTime(r.last.time) : ''}</td>
            <td class="more">
              <button
                title="Actions"
                onclick={(e) => {
                  e.stopPropagation();
                  menu(r);
                }}><Ellipsis size={14} /></button
              >
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}
{/snippet}

<div class="branches">
  <div class="bar">
    <button class="btn small" disabled={repo.busy || repo.info.head.unborn} onclick={() => actions.newBranch(repo)}><Plus size={13} /> New Branch</button>
    <button class="btn small" disabled={repo.busy} onclick={() => actions.fetchDialog(repo)}><RefreshCw size={13} /> Fetch</button>
    <span class="grow"></span>
    <label class="sort">
      Sort
      <select bind:value={sort}>
        <option value="recent">Most recent</option>
        <option value="name">Name</option>
      </select>
    </label>
  </div>
  <div class="scroll">
    {@render table('Local', rows.local)}
    {@render table('Remote', rows.remote)}
  </div>
</div>

<style>
  .branches {
    height: 100%;
    display: flex;
    flex-direction: column;
  }
  .bar {
    flex: none;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 16px;
    border-bottom: 1px solid var(--border);
  }
  .grow {
    flex: 1;
  }
  .sort {
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--fg-muted);
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow: auto;
    padding: 4px 16px 24px;
  }
  h3 {
    margin: 14px 0 6px;
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.6px;
    text-transform: uppercase;
    color: var(--fg-muted);
  }
  .count {
    margin-left: 4px;
    font-weight: 400;
  }
  .none {
    margin: 0 0 8px;
    color: var(--fg-muted);
  }
  table {
    width: 100%;
    border-collapse: collapse;
    table-layout: fixed;
  }
  th {
    text-align: left;
    font-weight: 500;
    font-size: 12px;
    color: var(--fg-muted);
    padding: 4px 8px;
    border-bottom: 1px solid var(--border);
  }
  th:nth-child(1) {
    width: 28%;
  }
  th:nth-child(2) {
    width: 20%;
  }
  th:nth-child(4) {
    width: 13%;
  }
  th:nth-child(5) {
    width: 10%;
  }
  th:nth-child(6) {
    width: 32px;
  }
  td {
    padding: 0 8px;
    height: 30px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    border-bottom: 1px solid var(--border);
  }
  tbody tr:hover {
    background: var(--bg-hover);
  }
  tbody tr.picked {
    background: var(--bg-active);
  }
  tr.current .text {
    font-weight: 600;
  }
  .name {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }
  .text {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .name :global(svg) {
    flex: none;
    color: var(--fg-muted);
  }
  .name :global(.check) {
    color: var(--accent);
  }
  .muted {
    color: var(--fg-muted);
  }
  .gone {
    text-decoration: line-through;
  }
  .ab {
    margin-left: 6px;
    color: var(--fg);
    font-variant-numeric: tabular-nums;
  }
  .tag {
    flex: none;
    margin-left: 6px;
    padding: 0 6px;
    font-size: 11px;
    line-height: 16px;
    color: var(--fg-muted);
    border: 1px solid var(--border);
    border-radius: 8px;
  }
  .more button {
    display: flex;
    padding: 3px;
    color: var(--fg-muted);
    background: none;
    border: none;
    border-radius: 4px;
  }
  .more button:hover {
    background: var(--bg-active);
  }
  .pr {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    padding: 0 5px;
    font: inherit;
    font-size: 11.5px;
    color: var(--fg-muted);
    background: none;
    border: 1px solid var(--border);
    border-radius: 9px;
    font-variant-numeric: tabular-nums;
  }
  .pr:hover {
    color: var(--fg);
    background: var(--bg-hover);
  }
</style>
