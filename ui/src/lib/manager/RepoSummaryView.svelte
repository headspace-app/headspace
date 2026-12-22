<script lang="ts">
  // A repository in the Repository Manager: name, path and Open; facts (branch, changed
  // files, size, commits, first and last commit, who commits); remotes with links; and two tabs: Summary
  // (the README) and Statistics (commits per month, files by type).
  import { ExternalLink, FolderOpen } from '@lucide/svelte';
  import { fileSize, relativeTime, shortDate } from '../format';
  import * as ipc from '../ipc';
  import type { RepoSummary, Statistics } from '../ipc';
  import Markdown from '../ui/Markdown.svelte';
  import { workspace } from '../workspace.svelte';
  import { baseName, editIdentity } from './actions';

  let { path }: { path: string } = $props();

  let summary = $state<RepoSummary | null>(null);
  let stats = $state<Statistics | null>(null);
  let error = $state<string | null>(null);
  let statsError = $state<string | null>(null);
  let tab = $state<'summary' | 'statistics'>('summary');
  /** Who commits here: the repository's own name and email, or the global ones. */
  let identity = $state<{ text: string; own: boolean } | null>(null);

  async function loadIdentity(p: string) {
    const id = await ipc.repoIdentity(p).catch(() => null);
    if (p !== path) return;
    if (!id) identity = null;
    else {
      const own = !!(id.name || id.email);
      const name = id.name || id.global.name;
      const email = id.email || id.global.email;
      identity = { own, text: name || email ? `${name || '(no name)'} <${email || 'no email'}>` : 'Not set' };
    }
  }

  $effect(() => {
    void loadIdentity(path);
  });

  $effect(() => {
    const p = path;
    let stale = false;
    summary = null;
    stats = null;
    error = null;
    statsError = null;
    ipc
      .repoSummary(p)
      .then((s) => !stale && (summary = s))
      .catch((e) => !stale && (error = String(e)));
    return () => (stale = true);
  });

  $effect(() => {
    if (tab !== 'statistics' || stats || statsError || !summary) return;
    const p = path;
    ipc
      .repoStatistics(p)
      .then((s) => p === path && (stats = s))
      .catch((e) => p === path && (statsError = String(e)));
  });

  const open = (url: string) => void ipc.openUrl(url).catch((e) => (workspace.message = String(e)));

  const peak = $derived(stats ? Math.max(1, ...stats.months.map(([, n]) => n)) : 1);
  const totalBytes = $derived(stats ? stats.types.reduce((a, t) => a + t.bytes, 0) || 1 : 1);
  const monthName = (label: string) => {
    const [y, m] = label.split('-').map(Number);
    return new Date(Date.UTC(y, m - 1, 1)).toLocaleDateString(undefined, { month: 'short', year: 'numeric', timeZone: 'UTC' });
  };
  const typeName = (ext: string) => (ext === '' ? 'No extension' : ext === 'other' ? 'Other' : `.${ext}`);
</script>

<div class="summary">
  {#if error}
    <div class="message">
      <h2>{baseName(path)}</h2>
      <p class="error">{error}</p>
    </div>
  {:else if !summary}
    <p class="message muted">Reading {baseName(path)}…</p>
  {:else}
    <header>
      <div class="title">
        <h2>{summary.name}</h2>
        <span class="path selectable" title={summary.path}>{summary.path}</span>
      </div>
      <button class="btn primary" onclick={() => void workspace.openRepository(summary!.path)}><FolderOpen size={14} /> Open</button>
    </header>

    <dl class="facts">
      <div><dt>Branch</dt><dd>{summary.detached ? 'Detached HEAD' : (summary.branch ?? '—')}</dd></div>
      <div><dt>Changed files</dt><dd>{summary.changedFiles}</dd></div>
      <div><dt>Repository size</dt><dd>{fileSize(summary.size)}</dd></div>
      <div><dt>Commits</dt><dd>{summary.commits.toLocaleString()}</dd></div>
      <div><dt>Initial commit</dt><dd>{summary.firstCommit ? shortDate(summary.firstCommit) : '—'}</dd></div>
      <div class="wide">
        <dt>Commits as</dt>
        <dd class="identity">
          <span title={identity?.own ? 'Set for this repository' : 'The global name and email'}>{identity?.text ?? '—'}{#if identity && !identity.own}<span class="muted"> (global)</span>{/if}</span>
          <button class="link" onclick={async () => (await editIdentity(path), void loadIdentity(path))}>Change…</button>
        </dd>
      </div>
      <div><dt>Last commit</dt><dd title={summary.lastCommit ? shortDate(summary.lastCommit) : ''}>{summary.lastCommit ? relativeTime(summary.lastCommit) : '—'}</dd></div>
    </dl>

    {#if summary.remotes.length}
      <div class="remotes">
        {#each summary.remotes as r (r.name)}
          <div class="remote">
            <span class="remote-name">{r.name}</span>
            <span class="url selectable" title={r.url}>{r.url}</span>
            {#if r.webUrl}
              <button class="link" onclick={() => open(r.webUrl!)}>Repository <ExternalLink size={11} /></button>
              {#if r.issuesUrl}
                <button class="link" onclick={() => open(r.issuesUrl!)}>Issues <ExternalLink size={11} /></button>
              {/if}
              {#if r.pullsUrl}
                <button class="link" onclick={() => open(r.pullsUrl!)}>Pull Requests <ExternalLink size={11} /></button>
              {/if}
            {/if}
          </div>
        {/each}
      </div>
    {/if}

    <div class="tabs" role="tablist">
      <button role="tab" aria-selected={tab === 'summary'} class:on={tab === 'summary'} onclick={() => (tab = 'summary')}>Summary</button>
      <button role="tab" aria-selected={tab === 'statistics'} class:on={tab === 'statistics'} onclick={() => (tab = 'statistics')}>Statistics</button>
    </div>

    <div class="pane">
      {#if tab === 'summary'}
        {#if summary.readmeHtml}
          <div class="readme"><Markdown html={summary.readmeHtml} /></div>
        {:else}
          <p class="muted">No README in this repository.</p>
        {/if}
      {:else if statsError}
        <p class="error">{statsError}</p>
      {:else if !stats}
        <p class="muted">Counting…</p>
      {:else}
        <h3>Commits per month <span class="muted">(last 12 months, from HEAD)</span></h3>
        <div class="bars" role="img" aria-label="Commits per month">
          {#each stats.months as [label, n] (label)}
            <div class="bar" title="{monthName(label)}: {n} {n === 1 ? 'commit' : 'commits'}">
              <div class="fill" style:height="{(n / peak) * 100}%" class:zero={n === 0}></div>
            </div>
          {/each}
        </div>
        <div class="axis">
          <span>{monthName(stats.months[0][0])}</span>
          <span>{monthName(stats.months[stats.months.length - 1][0])}</span>
        </div>

        <h3>Files by type <span class="muted">({stats.files.toLocaleString()} files at HEAD)</span></h3>
        <table>
          <thead><tr><th>Type</th><th class="num">Files</th><th class="num">Size</th><th>Share of size</th></tr></thead>
          <tbody>
            {#each stats.types as t (t.ext)}
              <tr>
                <td class="mono">{typeName(t.ext)}</td>
                <td class="num">{t.files.toLocaleString()}</td>
                <td class="num">{fileSize(t.bytes)}</td>
                <td class="share">
                  <span class="meter"><span style:width="{(t.bytes / totalBytes) * 100}%"></span></span>
                  <span class="pct">{Math.round((t.bytes / totalBytes) * 100)}%</span>
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}
    </div>
  {/if}
</div>

<style>
  .summary {
    height: 100%;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  header {
    flex: none;
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 18px 24px 12px;
  }
  .title {
    flex: 1;
    min-width: 0;
  }
  h2 {
    margin: 0 0 2px;
    font-size: 18px;
  }
  .path,
  .url {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 12px;
    color: var(--fg-muted);
  }
  header .btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .facts {
    flex: none;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
    gap: 8px;
    margin: 0;
    padding: 0 24px 12px;
  }
  .facts div {
    padding: 8px 10px;
    background: var(--bg-chip);
    border: 1px solid var(--border);
    border-radius: 7px;
  }
  dt {
    font-size: 11.5px;
    color: var(--fg-muted);
  }
  .facts .wide {
    grid-column: span 2;
  }
  .identity {
    display: flex;
    align-items: baseline;
    gap: 8px;
    font-size: 13px;
  }
  .identity > span {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .identity .muted {
    font-weight: 400;
    color: var(--fg-muted);
  }
  dd {
    margin: 2px 0 0;
    font-size: 14px;
    font-weight: 600;
  }
  .remotes {
    flex: none;
    padding: 0 24px 10px;
  }
  .remote {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 24px;
  }
  .remote-name {
    flex: none;
    font-weight: 600;
  }
  .url {
    flex: 1;
    min-width: 0;
  }
  .link {
    flex: none;
    display: inline-flex;
    align-items: center;
    gap: 3px;
    padding: 0;
    font: inherit;
    font-size: 12px;
    color: var(--accent);
    background: none;
    border: none;
  }
  .tabs {
    flex: none;
    display: flex;
    gap: 2px;
    padding: 0 20px;
    border-bottom: 1px solid var(--border);
  }
  .tabs button {
    padding: 6px 12px;
    font: inherit;
    font-size: 12.5px;
    color: var(--fg-muted);
    background: none;
    border: none;
    border-bottom: 2px solid transparent;
  }
  .tabs button.on {
    color: var(--fg);
    border-bottom-color: var(--accent);
  }
  .pane {
    flex: 1;
    min-height: 0;
    overflow: auto;
    padding: 16px 24px 24px;
  }
  .readme {
    max-width: 900px;
  }
  h3 {
    margin: 0 0 10px;
    font-size: 13px;
  }
  h3 .muted {
    font-weight: 400;
  }
  .bars {
    display: flex;
    align-items: flex-end;
    gap: 6px;
    max-width: 640px;
    height: 120px;
    border-bottom: 1px solid var(--border-strong);
  }
  .bar {
    flex: 1;
    height: 100%;
    display: flex;
    align-items: flex-end;
  }
  .fill {
    width: 100%;
    min-height: 2px;
    background: var(--accent);
    border-radius: 4px 4px 0 0;
  }
  .fill.zero {
    background: transparent;
  }
  .bar:hover .fill:not(.zero) {
    background: var(--accent-hover);
  }
  .axis {
    display: flex;
    justify-content: space-between;
    max-width: 640px;
    margin: 4px 0 24px;
    font-size: 11.5px;
    color: var(--fg-muted);
  }
  table {
    border-collapse: collapse;
    min-width: 520px;
  }
  th {
    font-size: 11.5px;
    font-weight: 500;
    color: var(--fg-muted);
    text-align: left;
  }
  th,
  td {
    padding: 4px 12px 4px 0;
    border-bottom: 1px solid var(--border);
  }
  .num {
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  .mono {
    font-family: var(--font-mono);
    font-size: 12px;
  }
  .share {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 220px;
  }
  .meter {
    flex: 1;
    height: 6px;
    background: var(--bg-chip);
    border-radius: 3px;
    overflow: hidden;
  }
  .meter span {
    display: block;
    height: 100%;
    background: var(--accent);
  }
  .pct {
    width: 36px;
    font-size: 11.5px;
    color: var(--fg-muted);
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  .message {
    padding: 24px;
  }
  .muted {
    color: var(--fg-muted);
  }
  .error {
    color: var(--danger);
    white-space: pre-wrap;
  }
</style>
