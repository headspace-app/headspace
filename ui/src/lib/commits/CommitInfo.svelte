<script lang="ts">
  // The left side of the commit pane: subject, author and committer, date, SHA, parents, refs,
  // message body, then the changed files; the selected file's diff shows to the right.
  import Linked from '../pulls/Linked.svelte';
  import { Copy } from '@lucide/svelte';
  import { writeText } from '../clipboard';
  import FileList from '../files/FileList.svelte';
  import ViewToggle from '../files/ViewToggle.svelte';
  import { longDate, shortSha } from '../format';
  import type { CommitDetails, FileChange, Signature } from '../ipc';
  import type { RepoTab } from '../repo/repo.svelte';
  import Avatar from '../ui/Avatar.svelte';
  import { fileEntries } from '../repo/history';
  import { popup } from '../ui/menu';
  import RefPill from '../ui/RefPill.svelte';
  import StatusBadge from '../ui/StatusBadge.svelte';

  interface Props {
    repo: RepoTab;
    details: CommitDetails;
    selected: string | null;
    onselect: (path: string) => void;
  }
  let { repo, details, selected, onselect }: Props = $props();

  function fileMenu(f: FileChange) {
    onselect(f.path);
    // A deleted file has no content at this commit to blame.
    const entries = f.status === 'deleted' ? fileEntries(repo, f.path, null).slice(1) : fileEntries(repo, f.path, details.oid);
    void popup([...entries, 'separator', { label: 'Copy Path', action: () => void writeText(f.path) }]);
  }

  let mode = $state<'tree' | 'list'>('list');

  const sameSignature = (a: Signature, b: Signature) => a.name === b.name && a.email === b.email && a.time === b.time;
  const totals = $derived(
    details.files.reduce((t, f) => ({ add: t.add + f.additions, del: t.del + f.deletions }), { add: 0, del: 0 }),
  );
</script>

{#snippet person(label: string, s: Signature)}
  <dt>{label}</dt>
  <dd class="person">
    <Avatar name={s.name} email={s.email} size={16} />
    <span class="name">{s.name}</span>
    <span class="muted email">{s.email}</span>
  </dd>
{/snippet}

<div class="info">
  <div class="top">
    <div class="subject selectable"><Linked text={details.summary} issues={repo.issuesUrl} /></div>

    <dl>
      {@render person('Author', details.author)}
      {#if !sameSignature(details.author, details.committer)}{@render person('Committer', details.committer)}{/if}
      <dt>Date</dt>
      <dd>{longDate(details.author.time, details.author.offsetMinutes)}</dd>
      <dt>SHA</dt>
      <dd class="sha">
        <span class="mono selectable">{shortSha(details.oid)}</span>
        <button class="copy" title="Copy full SHA" onclick={() => void writeText(details.oid)}><Copy size={12} /></button>
      </dd>
      {#if details.parents.length}
        <dt>{details.parents.length > 1 ? 'Parents' : 'Parent'}</dt>
        <dd>
          {#each details.parents as p (p)}
            <button class="link mono" onclick={() => void repo.selectOid(p)}>{shortSha(p)}</button>{' '}
          {/each}
        </dd>
      {/if}
      {#if details.refs.length}
        <dt>Refs</dt>
        <dd class="refs">{#each details.refs as label (label.kind + label.name)}<RefPill {label} />{/each}</dd>
      {/if}
    </dl>

    {#if details.body}<div class="body selectable"><Linked text={details.body} issues={repo.issuesUrl} /></div>{/if}
  </div>

  <div class="files-head">
    <span>
      {details.files.length.toLocaleString()} {details.files.length === 1 ? 'file' : 'files'}
      {#if details.files.length}<span class="add">+{totals.add.toLocaleString()}</span> <span class="del">−{totals.del.toLocaleString()}</span>{/if}
    </span>
    <ViewToggle bind:mode />
  </div>
  <div class="files">
    {#if details.files.length === 0}
      <p class="muted empty">No files changed.</p>
    {:else}
      <FileList
        items={details.files}
        pathOf={(f: FileChange) => f.path}
        {selected}
        onselect={(f: FileChange) => onselect(f.path)}
        oncontext={(f: FileChange) => fileMenu(f)}
        {mode}
      >
        {#snippet badge(f: FileChange)}<StatusBadge status={f.status} />{/snippet}
      </FileList>
    {/if}
  </div>
</div>

<style>
  .info {
    height: 100%;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .top {
    flex: none;
    max-height: 55%;
    overflow: auto;
    padding: 12px 14px 10px;
    border-bottom: 1px solid var(--border);
  }
  .subject {
    font-size: 14px;
    font-weight: 600;
    line-height: 1.35;
  }
  dl {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: 5px 12px;
    align-items: center;
    margin: 10px 0 0;
    font-size: 12.5px;
  }
  dt {
    color: var(--fg-muted);
  }
  dd {
    margin: 0;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 6px;
    overflow: hidden;
    white-space: nowrap;
  }
  .person .name {
    flex: none;
  }
  .email {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .refs {
    flex-wrap: wrap;
    gap: 4px;
  }
  .muted {
    color: var(--fg-muted);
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
  .copy {
    display: flex;
    padding: 2px;
    color: var(--fg-muted);
    background: none;
    border: none;
    border-radius: 4px;
  }
  .copy:hover {
    color: var(--fg);
    background: var(--bg-hover);
  }
  .link {
    padding: 0;
    font: inherit;
    font-family: var(--font-mono);
    font-size: 12px;
    color: var(--accent);
    background: none;
    border: none;
    cursor: pointer;
  }
  .link:hover {
    text-decoration: underline;
  }
  .body {
    margin-top: 10px;
    white-space: pre-wrap;
    font-size: 12.5px;
    line-height: 1.5;
  }
  .files-head {
    flex: none;
    display: flex;
    align-items: center;
    justify-content: space-between;
    height: 30px;
    padding: 0 6px 0 14px;
    font-size: 12px;
    color: var(--fg-muted);
    border-bottom: 1px solid var(--border);
  }
  .add {
    margin-left: 6px;
    color: var(--status-added);
  }
  .del {
    color: var(--status-deleted);
  }
  .files {
    flex: 1;
    min-height: 0;
    overflow: auto;
  }
  .empty {
    padding: 12px 14px;
    margin: 0;
  }
</style>
