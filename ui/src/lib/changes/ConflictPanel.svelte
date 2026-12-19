<script lang="ts">
  // A conflicted file: what each side did to it, buttons to take one side, open the merge
  // tool or mark it resolved, and the file as it is now with its conflict regions marked.
  // Resolve… opens the conflict resolver window (one choice per conflict).
  import { GitMerge, TriangleAlert } from '@lucide/svelte';
  import * as ipc from '../ipc';
  import type { ConflictSides, SideChange, StatusFile } from '../ipc';
  import type { RepoTab } from '../repo/repo.svelte';
  import { openResolver } from '../repo/history';
  import { confirmAction } from '../ui/confirm';
  import { hasConflictMarkers, markConflicts, sideLabels } from './operation';

  /** Bigger files are not previewed. */
  const MAX_PREVIEW = 512 * 1024;

  let { repo, file }: { repo: RepoTab; file: StatusFile } = $props();

  let sides = $state<ConflictSides | null>(null);
  let text = $state<string | null>(null);
  let error = $state<string | null>(null);

  $effect(() => {
    const path = file.path;
    void repo.statusVersion;
    let stale = false;
    error = null;
    ipc
      .repoConflict(repo.id, path)
      .then((s) => !stale && (sides = s))
      .catch((e) => !stale && (error = String(e)));
    ipc
      .repoWorkingBytes(repo.id, path, false, 'new')
      .then((buf) => {
        if (stale) return;
        const bytes = new Uint8Array(buf);
        text = bytes.length > MAX_PREVIEW || bytes.includes(0) ? null : new TextDecoder().decode(bytes);
      })
      .catch(() => !stale && (text = null));
    return () => (stale = true);
  });

  const labels = $derived(sideLabels(repo.operation));
  const lines = $derived(text === null ? [] : markConflicts(text));
  const words: Record<SideChange, string> = { added: 'Added the file', modified: 'Changed the file', deleted: 'Deleted the file' };

  async function markResolved() {
    if (text !== null && hasConflictMarkers(text)) {
      const ok = await confirmAction(`“${file.path}” still contains conflict markers (<<<<<<<, >>>>>>>). Mark it as resolved anyway?`, 'Mark Resolved');
      if (!ok) return;
    }
    await repo.stage([file.path]);
  }
</script>

<div class="panel">
  <header>
    <TriangleAlert size={16} />
    <h3>Merge Conflict</h3>
    <span class="path">{file.path}</span>
  </header>
  {#if error}<p class="error">{error}</p>{/if}
  <div class="cards">
    {#each [true, false] as ours (ours)}
      {@const change = sides ? (ours ? sides.ours : sides.theirs) : null}
      <div class="card">
        <div class="card-title">{ours ? labels.ours : labels.theirs}</div>
        <div class="card-change">{change ? words[change] : '…'}</div>
        <button class="btn" disabled={repo.busy || !sides} onclick={() => repo.takeSide(file.path, ours)}>
          {change === 'deleted' ? 'Take Deletion' : ours ? 'Take Ours' : 'Take Theirs'}
        </button>
      </div>
    {/each}
  </div>
  <div class="actions">
    <button class="btn primary" disabled={repo.busy || text === null} onclick={() => openResolver(repo, file.path)} title="Choose a side for each conflict in a window">
      Resolve…
    </button>
    <button class="btn" disabled={repo.busy} onclick={() => repo.mergeTool(file.path)} title="Uses git's merge.tool setting">
      <GitMerge size={14} /> Open in Merge Tool
    </button>
    <button class="btn" disabled={repo.busy} onclick={markResolved} title="Stage the file as it is now">Mark as Resolved</button>
  </div>
  <div class="preview">
    {#if text === null}
      <p class="muted">{sides?.ours === 'deleted' || sides?.theirs === 'deleted' ? 'One side deleted this file.' : 'No preview for this file.'}</p>
    {:else}
      <pre>{#each lines as l, i (i)}<div class="line {l.region}">{l.text || ' '}</div>{/each}</pre>
    {/if}
  </div>
</div>

<style>
  .panel {
    height: 100%;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  header {
    flex: none;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 14px 16px 6px;
    color: var(--status-conflict);
  }
  h3 {
    margin: 0;
    font-size: 14px;
    color: var(--fg);
  }
  .path {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--fg-muted);
  }
  .cards {
    flex: none;
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
    padding: 8px 16px;
  }
  .card {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 6px;
    padding: 12px;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--bg-sidebar);
  }
  .card-title {
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 100%;
    white-space: nowrap;
  }
  .card-change {
    color: var(--fg-muted);
    margin-bottom: 4px;
  }
  .actions {
    flex: none;
    display: flex;
    gap: 8px;
    padding: 4px 16px 12px;
    border-bottom: 1px solid var(--border);
  }
  .preview {
    flex: 1;
    min-height: 0;
    overflow: auto;
  }
  pre {
    margin: 0;
    padding: 8px 0;
    font: 12px/20px var(--font-mono);
    min-width: fit-content;
    user-select: text;
    -webkit-user-select: text;
  }
  .line {
    padding: 0 12px;
    white-space: pre;
  }
  .marker {
    color: var(--status-conflict);
    font-weight: 600;
    background: color-mix(in srgb, var(--status-conflict) 12%, transparent);
  }
  .ours {
    background: var(--diff-add-bg);
  }
  .base {
    background: var(--bg-hover);
  }
  .theirs {
    background: color-mix(in srgb, var(--accent) 12%, transparent);
  }
  .muted {
    margin: 24px;
    text-align: center;
    color: var(--fg-muted);
  }
  .error {
    margin: 0 16px;
    color: var(--danger);
  }
</style>
