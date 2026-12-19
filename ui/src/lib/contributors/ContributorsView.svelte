<script lang="ts">
  // Contributors: everyone who committed to the listed branches (as .mailmap names them),
  // by number of commits, with weekly activity over the last year. Clicking one shows their
  // commits in the commit list.
  import { Users } from '@lucide/svelte';
  import { relativeTime, shortDate } from '../format';
  import * as ipc from '../ipc';
  import type { Contributor } from '../ipc';
  import type { RepoTab } from '../repo/repo.svelte';
  import Avatar from '../ui/Avatar.svelte';
  import Placeholder from '../ui/Placeholder.svelte';
  import { filterPeople, totalWeeks } from './activity';
  import WeekBars from './WeekBars.svelte';

  let { repo }: { repo: RepoTab } = $props();

  let people = $state<Contributor[] | null>(null);
  let error = $state<string | null>(null);
  let query = $state('');

  // Reload when the commit list does (new commits, other branches shown).
  $effect(() => {
    void repo.count;
    let stale = false;
    ipc
      .repoContributors(repo.id)
      .then((p) => !stale && (people = p))
      .catch((e) => !stale && (error = String(e)));
    return () => (stale = true);
  });

  const total = $derived(people?.reduce((n, p) => n + p.commits, 0) ?? 0);
  const weeks = $derived(people ? totalWeeks(people) : []);
  const recent = $derived(weeks.reduce((a, b) => a + b, 0));
  const shown = $derived(people ? filterPeople(people, query) : []);
  const top = $derived(people?.[0]?.commits ?? 1);
  const pct = (n: number) => (total ? Math.round((n / total) * 1000) / 10 : 0);
</script>

{#if error}
  <p class="message error">{error}</p>
{:else if !people}
  <p class="message">Counting commits…</p>
{:else if people.length === 0}
  <Placeholder icon={Users} title="No contributors yet" text="This repository has no commits." />
{:else}
  <div class="view">
    <section class="summary">
      <div class="stats">
        <div><span class="num">{people.length}</span><span class="what">{people.length === 1 ? 'contributor' : 'contributors'}</span></div>
        <div><span class="num">{total.toLocaleString()}</span><span class="what">commits</span></div>
        <div><span class="num">{recent.toLocaleString()}</span><span class="what">in the last 52 weeks</span></div>
      </div>
      <div class="chart">
        <div class="chart-title">Commits per week, last 52 weeks</div>
        <WeekBars {weeks} height={56} label="Commits per week over the last 52 weeks, {recent} in total" />
      </div>
    </section>
    <div class="tools">
      <input type="search" placeholder="Filter by name or email" bind:value={query} aria-label="Filter contributors" />
      <span class="hint">Click a contributor to see their commits</span>
    </div>
    <table>
      <thead>
        <tr>
          <th class="who">Contributor</th>
          <th class="count">Commits</th>
          <th class="share">Share</th>
          <th class="activity">Last 52 weeks</th>
          <th class="when">Active</th>
        </tr>
      </thead>
      <tbody>
        {#each shown as p (p.email.toLowerCase())}
          <tr onclick={() => repo.showAuthor(p.email)} title="Show {p.name}'s commits">
            <td class="who">
              <Avatar name={p.name} email={p.email} size={22} />
              <span class="names"><span class="name">{p.name}</span><span class="email">{p.email}</span></span>
            </td>
            <td class="count">{p.commits.toLocaleString()}</td>
            <td class="share">
              <span class="meter"><span style:width="{(p.commits / top) * 100}%"></span></span>
              <span class="pct">{pct(p.commits)}%</span>
            </td>
            <td class="activity"><WeekBars weeks={p.weeks} height={22} label="{p.name}: commits per week" /></td>
            <td class="when" title="{shortDate(p.first)} – {shortDate(p.last)}">{relativeTime(p.last)}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
{/if}

<style>
  .view {
    height: 100%;
    overflow: auto;
    padding: 16px 20px;
    box-sizing: border-box;
  }
  .summary {
    display: flex;
    gap: 32px;
    align-items: flex-end;
    padding-bottom: 16px;
    border-bottom: 1px solid var(--border);
  }
  .stats {
    display: flex;
    gap: 28px;
  }
  .stats div {
    display: flex;
    flex-direction: column;
  }
  .num {
    font-size: 22px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .what {
    font-size: 12px;
    color: var(--fg-muted);
  }
  .chart {
    flex: 1;
    min-width: 200px;
  }
  .chart-title {
    margin-bottom: 4px;
    font-size: 12px;
    color: var(--fg-muted);
  }
  .tools {
    display: flex;
    align-items: center;
    gap: 12px;
    margin: 14px 0 8px;
  }
  .tools input {
    width: 260px;
  }
  .hint {
    font-size: 12px;
    color: var(--fg-muted);
  }
  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 13px;
  }
  th {
    padding: 6px 8px;
    font-size: 12px;
    font-weight: 500;
    color: var(--fg-muted);
    text-align: left;
    border-bottom: 1px solid var(--border);
  }
  td {
    padding: 6px 8px;
    border-bottom: 1px solid var(--border);
  }
  tbody tr {
    cursor: pointer;
  }
  tbody tr:hover {
    background: var(--bg-hover);
  }
  td.who {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .names {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .email {
    font-size: 12px;
    color: var(--fg-muted);
  }
  .count,
  .pct {
    font-variant-numeric: tabular-nums;
  }
  th.count,
  td.count {
    width: 80px;
    text-align: right;
  }
  .share {
    width: 160px;
  }
  td.share {
    display: table-cell;
  }
  .meter {
    display: inline-block;
    width: 90px;
    height: 6px;
    margin-right: 8px;
    vertical-align: middle;
    background: var(--bg-chip);
    border-radius: 3px;
    overflow: hidden;
  }
  .meter span {
    display: block;
    height: 100%;
    background: var(--accent);
    border-radius: 3px;
  }
  .pct {
    font-size: 12px;
    color: var(--fg-muted);
  }
  .activity {
    width: 220px;
  }
  .when {
    width: 100px;
    color: var(--fg-muted);
    font-size: 12px;
  }
  .message {
    padding: 20px;
    color: var(--fg-muted);
  }
  .error {
    color: var(--danger);
  }
</style>
