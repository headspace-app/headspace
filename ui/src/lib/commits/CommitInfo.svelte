<script lang="ts">
  // The Commit tab: author and committer, refs, SHA, parents, message, changed files (each
  // can expand to show its diff inline).
  import { longDate, shortSha } from '../format';
  import type { CommitDetails, Signature } from '../ipc';
  import DiffView from '../diff/DiffView.svelte';
  import type { RepoTab } from '../repo/repo.svelte';
  import Avatar from '../ui/Avatar.svelte';
  import RefPill from '../ui/RefPill.svelte';
  import StatusBadge from '../ui/StatusBadge.svelte';
  import { SvelteSet } from 'svelte/reactivity';

  /** Files expanded by "Expand All" at most (more would make one huge page). */
  const EXPAND_LIMIT = 50;

  let { repo, details, onopenfile }: { repo: RepoTab; details: CommitDetails; onopenfile: (path: string) => void } =
    $props();

  const expanded = new SvelteSet<string>();
  $effect(() => {
    void details.oid;
    expanded.clear();
  });
  const allExpanded = $derived(details.files.length > 0 && details.files.slice(0, EXPAND_LIMIT).every((f) => expanded.has(f.path)));

  function toggleAll() {
    if (allExpanded) expanded.clear();
    else for (const f of details.files.slice(0, EXPAND_LIMIT)) expanded.add(f.path);
  }
  function toggle(path: string) {
    if (expanded.has(path)) expanded.delete(path);
    else expanded.add(path);
  }
  const sameSignature = (a: Signature, b: Signature) => a.name === b.name && a.email === b.email && a.time === b.time;
</script>

{#snippet person(label: string, s: Signature)}
  <div class="person">
    <Avatar name={s.name} email={s.email} size={52} />
    <div>
      <div class="label">{label}</div>
      <div class="who"><strong>{s.name}</strong> <span class="muted">{s.email}</span></div>
      <div class="muted">{longDate(s.time, s.offsetMinutes)}</div>
    </div>
  </div>
{/snippet}

<div class="info">
  <div class="people">
    {@render person('AUTHOR', details.author)}
    {#if !sameSignature(details.author, details.committer)}{@render person('COMMITTER', details.committer)}{/if}
  </div>

  <dl>
    {#if details.refs.length}
      <dt>REFS</dt>
      <dd class="refs">{#each details.refs as label (label.kind + label.name)}<RefPill {label} />{/each}</dd>
    {/if}
    <dt>SHA</dt>
    <dd class="mono selectable">{details.oid}</dd>
    {#if details.parents.length}
      <dt>{details.parents.length > 1 ? 'PARENTS' : 'PARENT'}</dt>
      <dd>
        {#each details.parents as p (p)}
          <button class="link mono" onclick={() => void repo.selectOid(p)}>{shortSha(p)}</button>{' '}
        {/each}
      </dd>
    {/if}
  </dl>

  <div class="message selectable">
    <div class="subject">{details.summary}</div>
    {#if details.body}<div class="body">{details.body}</div>{/if}
  </div>

  <div class="files">
    <div class="files-head">
      <span class="muted">{details.files.length} {details.files.length === 1 ? 'file' : 'files'} changed</span>
      {#if details.files.length}
        <button class="link" onclick={toggleAll}>{allExpanded ? 'Collapse All' : 'Expand All'}</button>
      {/if}
    </div>
    {#each details.files as f (f.path)}
      <div class="file">
        <button class="file-row" onclick={() => toggle(f.path)} ondblclick={() => onopenfile(f.path)} title="Click to show the diff; double-click to open it in Changes">
          <StatusBadge status={f.status} />
          <span class="path">{#if f.oldPath}<span class="muted">{f.oldPath} → </span>{/if}{f.path}</span>
          {#if !f.binary}<span class="stats"><span class="add">+{f.additions}</span> <span class="del">−{f.deletions}</span></span>{/if}
        </button>
        {#if expanded.has(f.path)}
          <div class="inline-diff"><DiffView target={{ kind: 'commit', repoId: repo.id, oid: details.oid }} file={f} auto header={false} /></div>
        {/if}
      </div>
    {/each}
  </div>
</div>

<style>
  .info {
    max-width: 1100px;
    margin: 0 auto;
    padding: 20px 32px 32px;
  }
  .people {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 24px;
  }
  .person {
    display: flex;
    gap: 14px;
    align-items: flex-start;
    min-width: 0;
  }
  .person > div {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .label {
    font-size: 11px;
    letter-spacing: 0.5px;
    color: var(--fg-muted);
  }
  .who {
    font-size: 14px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .muted {
    color: var(--fg-muted);
  }
  dl {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: 6px 12px;
    align-items: center;
    margin: 20px 0 0 14px;
  }
  dt {
    font-size: 11px;
    letter-spacing: 0.5px;
    color: var(--fg-muted);
    text-align: right;
  }
  dd {
    margin: 0;
    min-width: 0;
  }
  .refs {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  .mono {
    font-family: var(--font-mono);
    font-size: 12px;
  }
  .selectable {
    user-select: text;
    -webkit-user-select: text;
    cursor: text;
  }
  .link {
    padding: 0;
    font: inherit;
    color: var(--accent);
    background: none;
    border: none;
    text-decoration: underline;
    cursor: pointer;
  }
  .message {
    margin-top: 18px;
    padding: 16px 0;
    border-top: 1px solid var(--border);
    border-bottom: 1px solid var(--border);
  }
  .subject {
    font-size: 15px;
    font-weight: 600;
  }
  .body {
    margin-top: 10px;
    white-space: pre-wrap;
    font-family: var(--font-mono);
    font-size: 12px;
  }
  .files-head {
    display: flex;
    justify-content: space-between;
    margin: 14px 0 6px;
  }
  .file-row {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 4px 6px;
    font: inherit;
    color: var(--fg);
    text-align: left;
    background: none;
    border: none;
    border-radius: 4px;
  }
  .file-row:hover {
    background: var(--bg-hover);
  }
  .path {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .stats {
    font-size: 12px;
    font-variant-numeric: tabular-nums;
  }
  .add {
    color: var(--status-added);
  }
  .del {
    color: var(--status-deleted);
  }
  .inline-diff {
    margin: 4px 0 12px;
    border: 1px solid var(--border);
    border-radius: 6px;
    overflow: hidden;
  }
</style>
