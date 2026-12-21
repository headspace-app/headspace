<script lang="ts">
  import { REVEAL_LABEL } from '../platform';
  import { fileEntries, openResolver } from '../repo/history';
  import { lfsPatternFor, lfsTrack } from '../repo/linked';
  // Local Changes: unstaged files over staged files and the commit box on the left, the
  // selected file's diff on the right. Double-click (or Enter) moves a file across; hunk and
  // line buttons in the diff stage, unstage or discard parts of it.
  import { writeText } from '../clipboard';
  import DiffView from '../diff/DiffView.svelte';
  import type { DiffTarget } from '../diff/target';
  import FileList from '../files/FileList.svelte';
  import ViewToggle from '../files/ViewToggle.svelte';
  import type { LineAction, LineRef, StatusFile } from '../ipc';
  import * as ipc from '../ipc';
  import type { RepoTab } from '../repo/repo.svelte';
  import { confirmDanger } from '../ui/confirm';
  import { popup, type MenuEntry } from '../ui/menu';
  import { panes, setPane } from '../ui/panes.svelte';
  import Splitter from '../ui/Splitter.svelte';
  import StatusBadge from '../ui/StatusBadge.svelte';
  import CommitBox from './CommitBox.svelte';
  import ConflictPanel from './ConflictPanel.svelte';
  import { discardMessage, ignorePatterns, pickAfterChange } from './changes';

  let { repo }: { repo: RepoTab } = $props();

  let mode = $state<'tree' | 'list'>('list');
  let column = $state(600);

  const unstaged = $derived(repo.status.unstaged);
  const staged = $derived(repo.status.staged);

  /** The file shown in the diff: a path and which list it is in. */
  let pick = $state<{ path: string; staged: boolean } | null>(null);
  const selected = $derived(pickAfterChange(pick, unstaged, staged));
  const file = $derived(selected && (selected.staged ? staged : unstaged).find((f) => f.path === selected.path));
  const target = $derived<DiffTarget>({ kind: 'working', repoId: repo.id, staged: selected?.staged ?? false });

  const paths = (files: StatusFile[]) => files.map((f) => f.path);

  async function discard(files: StatusFile[]) {
    if (files.length === 0) return;
    if (!(await confirmDanger(discardMessage(files), 'Discard'))) return;
    await repo.discard(paths(files));
  }

  async function lineAction(action: LineAction, lines: LineRef[]) {
    if (!file) return;
    if (action === 'discard') {
      const n = lines.length;
      const ok = await confirmDanger(
        `Discard ${n} changed ${n === 1 ? 'line' : 'lines'} in “${file.path}”? This can't be undone.`,
        'Discard',
      );
      if (!ok) return;
    }
    await repo.applyLines(file.path, action, lines);
  }

  function menu(f: StatusFile, isStaged: boolean) {
    const entries: MenuEntry[] = isStaged
      ? [{ label: 'Unstage', action: () => void repo.unstage([f.path]) }]
      : f.status === 'conflicted'
        ? [
            { label: 'Resolve…', action: () => openResolver(repo, f.path) },
            'separator',
            { label: 'Take Ours', action: () => void repo.takeSide(f.path, true) },
            { label: 'Take Theirs', action: () => void repo.takeSide(f.path, false) },
            { label: 'Open in Merge Tool', action: () => void repo.mergeTool(f.path) },
            { label: 'Mark as Resolved', action: () => void repo.stage([f.path]) },
          ]
        : [
          { label: 'Stage', action: () => void repo.stage([f.path]) },
          { label: 'Discard Changes…', action: () => void discard([f]) },
        ];
    if (!isStaged && f.status === 'untracked') {
      entries.push('separator');
      for (const p of ignorePatterns(f.path)) entries.push({ label: `Ignore “${p}”`, action: () => void repo.ignore(p) });
    }
    if (repo.lfs?.version && f.status !== 'deleted' && f.status !== 'conflicted') {
      const pattern = lfsPatternFor(f.path);
      if (!repo.lfs.patterns.includes(pattern)) {
        entries.push('separator', { label: `Track “${pattern}” with Git LFS…`, action: () => void lfsTrack(repo, pattern) });
      }
    }
    if (f.status !== 'untracked' && f.status !== 'added' && f.status !== 'deleted') {
      entries.push('separator', ...fileEntries(repo, f.path, null));
    }
    entries.push(
      'separator',
      { label: REVEAL_LABEL, action: () => void ipc.repoReveal(repo.id, f.path).catch((e) => (repo.notice = String(e))) },
      { label: 'Copy Path', action: () => void writeText(f.path) },
      { label: 'Copy Full Path', action: () => void writeText(`${repo.info.path}/${f.path}`) },
    );
    void popup(entries);
  }
</script>

{#snippet list(files: StatusFile[], isStaged: boolean)}
  <FileList
    items={files}
    pathOf={(f: StatusFile) => f.path}
    selected={selected?.staged === isStaged ? selected.path : null}
    onselect={(f: StatusFile) => (pick = { path: f.path, staged: isStaged })}
    onactivate={(f: StatusFile) => f.status !== 'conflicted' && void (isStaged ? repo.unstage([f.path]) : repo.stage([f.path]))}
    oncontext={(f: StatusFile) => menu(f, isStaged)}
    {mode}
  >
    {#snippet badge(f: StatusFile)}<StatusBadge status={f.status} />{/snippet}
  </FileList>
{/snippet}

<div class="local">
  <div class="column" style:width="{panes.changesList}px" bind:clientHeight={column}>
    <section style:flex="{panes.unstagedShare} 1 0">
      <div class="head">
        <span class="title">Unstaged Files</span>
        <span class="count">{unstaged.length.toLocaleString()}</span>
        <span class="grow"></span>
        <ViewToggle bind:mode />
        <button class="btn small" disabled={!unstaged.length || repo.busy} onclick={() => discard(unstaged.filter((f) => f.status !== 'conflicted'))} title="Discard all unstaged changes">Discard All…</button>
        <button class="btn small" disabled={!unstaged.length || repo.busy} onclick={() => repo.stage(paths(unstaged.filter((f) => f.status !== 'conflicted')))}
          title="Stage every file except unresolved conflicts">Stage All</button
        >
      </div>
      <div class="files">
        {#if unstaged.length}{@render list(unstaged, false)}{:else}<p class="empty">No unstaged changes</p>{/if}
      </div>
    </section>
    <Splitter
      axis="y"
      size={panes.unstagedShare * column}
      min={60}
      max={Math.max(60, column - 260)}
      onchange={(s) => setPane('unstagedShare', Math.min(0.9, Math.max(0.1, s / Math.max(1, column))))}
    />
    <section style:flex="{1 - panes.unstagedShare} 1 0">
      <div class="head">
        <span class="title">Staged Files</span>
        <span class="count">{staged.length.toLocaleString()}</span>
        <span class="grow"></span>
        <button class="btn small" disabled={!staged.length || repo.busy} onclick={() => repo.unstage(paths(staged))}>Unstage All</button>
      </div>
      <div class="files">
        {#if staged.length}{@render list(staged, true)}{:else}<p class="empty">Stage files to commit them</p>{/if}
      </div>
    </section>
    <CommitBox {repo} />
  </div>
  <Splitter axis="x" size={panes.changesList} min={240} max={800} onchange={(s) => setPane('changesList', s)} />
  <div class="diff">
    {#if file?.status === 'conflicted' && !selected?.staged}
      {#key file.path}<ConflictPanel {repo} {file} />{/key}
    {:else if file}
      <DiffView {target} {file} version={repo.statusVersion} onaction={lineAction} />
    {:else}
      <div class="placeholder">
        {#if unstaged.length || staged.length}Select a file to see its changes{:else}No local changes{/if}
      </div>
    {/if}
  </div>
</div>

<style>
  .local {
    height: 100%;
    display: flex;
  }
  .column {
    flex: none;
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  section {
    min-height: 60px;
    display: flex;
    flex-direction: column;
  }
  .head {
    flex: none;
    display: flex;
    align-items: center;
    gap: 6px;
    height: 30px;
    padding: 0 6px 0 12px;
    border-bottom: 1px solid var(--border);
    white-space: nowrap;
  }
  .title {
    font-weight: 600;
  }
  .count {
    color: var(--fg-muted);
    font-variant-numeric: tabular-nums;
  }
  .grow {
    flex: 1;
  }
  .files {
    flex: 1;
    min-height: 0;
    overflow: auto;
  }
  .empty,
  .placeholder {
    color: var(--fg-muted);
    text-align: center;
  }
  .empty {
    margin: 18px 12px;
  }
  .diff {
    flex: 1;
    min-width: 0;
  }
  .placeholder {
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
  }
</style>
