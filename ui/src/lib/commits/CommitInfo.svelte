<script lang="ts">
  // The commit pane's info: subject, author, date and SHA, then whatever else the commit has
  // (committer, parents, refs, message body) and the changed files.
  import Linked from '../pulls/Linked.svelte';
  import { Copy } from '@lucide/svelte';
  import { writeText } from '../clipboard';
  import { fileListPrefs } from '../files/prefs.svelte';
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

  const sameSignature = (a: Signature, b: Signature) => a.name === b.name && a.email === b.email && a.time === b.time;
  const totals = $derived(
    details.files.reduce((t, f) => ({ add: t.add + f.additions, del: t.del + f.deletions }), { add: 0, del: 0 }),
  );
</script>


<div class="info">
  <div class="top">
    <div class="subject selectable"><Linked text={details.summary} issues={repo.issuesUrl} /></div>

    <div class="byline">
      <Avatar name={details.author.name} email={details.author.email} size={30} />
      <div class="who">
        <span class="name" title={details.author.email}><b>{details.author.name}</b> <span class="muted">{details.author.email}</span></span>
        <span class="muted">{longDate(details.author.time, details.author.offsetMinutes)}</span>
      </div>
      <button class="tool sha" title="Copy full SHA" aria-label="Copy full SHA {shortSha(details.oid)}" onclick={() => void writeText(details.oid)}
        ><span class="mono">{shortSha(details.oid)}</span><Copy size={13} /></button
      >
    </div>

    {#if details.refs.length}
      <div class="refs">{#each details.refs as label (label.kind + label.name)}<RefPill {label} />{/each}</div>
    {/if}
    {#if details.body}<div class="body selectable"><Linked text={details.body} issues={repo.issuesUrl} /></div>{/if}
    <div class="facts">
      {#if !sameSignature(details.author, details.committer)}
        <span title={longDate(details.committer.time, details.committer.offsetMinutes)}><span class="muted">Committed by</span> {details.committer.name}, {longDate(details.committer.time, details.committer.offsetMinutes)}</span>
      {/if}
      {#if details.parents.length}<span>
        <span class="muted">{details.parents.length > 1 ? 'Parents' : 'Parent'}</span>
        {#each details.parents as p (p)}<button class="link mono" title="Go to this commit" onclick={() => void repo.selectOid(p)}>{shortSha(p)}</button>{' '}{/each}
      </span>{/if}
    </div>
  </div>

  <div class="files-head">
    <span>
      {details.files.length.toLocaleString()} {details.files.length === 1 ? 'file' : 'files'}
      {#if details.files.length}<span class="add">+{totals.add.toLocaleString()}</span> <span class="del">−{totals.del.toLocaleString()}</span>{/if}
    </span>
    <ViewToggle bind:mode={fileListPrefs.mode} />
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
        mode={fileListPrefs.mode}
      >
        {#snippet badge(f: FileChange)}<StatusBadge status={f.status} />{/snippet}
        {#snippet trail(f: FileChange)}{#if f.additions || f.deletions}<span class="add">+{f.additions.toLocaleString()}</span> <span class="del">−{f.deletions.toLocaleString()}</span>{/if}{/snippet}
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
    padding: 18px 20px 10px;
  }
  .subject {
    font-size: 17px;
    font-weight: 600;
    line-height: 1.35;
    overflow-wrap: anywhere;
  }
  .byline {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-top: 12px;
  }
  .who {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    font-size: 12px;
    white-space: nowrap;
  }
  .who span {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .name b {
    font-size: 13px;
    font-weight: 500;
  }
  .sha {
    margin-right: 0;
  }
  .refs {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    margin-top: 10px;
  }
  .facts {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 16px;
    margin-top: 10px;
    font-size: 12px;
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
    padding: 0 16px 0 20px;
    font-size: 12px;
    font-weight: 600;
    color: var(--fg-muted);
  }
  .add {
    margin-left: 6px;
    color: var(--success);
  }
  .del {
    color: var(--danger);
  }
  .files {
    flex: 1;
    min-height: 0;
    overflow: auto;
    padding: 0 6px;
  }
  .empty {
    padding: 12px 14px;
    margin: 0;
  }
</style>
