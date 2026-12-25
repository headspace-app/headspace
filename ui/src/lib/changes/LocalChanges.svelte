<script lang="ts">
  import { REVEAL_LABEL } from '../platform';
  import { fileEntries, openResolver } from '../repo/history';
  import { lfsLockEntries, lfsPatternFor, lfsTrack } from '../repo/linked';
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
  import { changesPrefs, setShowUntracked } from './prefs.svelte';
  import { Eye, EyeOff, Minus, Plus, Trash2, TriangleAlert } from '@lucide/svelte';

  let { repo }: { repo: RepoTab } = $props();

  let mode = $state<'tree' | 'list'>('tree');
  let column = $state(600);

  const untrackedCount = $derived(repo.status.unstaged.filter((f) => f.status === 'untracked').length);
  /** Untracked files are left out while hidden (Stage All and Discard All too). */
  const unstaged = $derived(changesPrefs.showUntracked ? repo.status.unstaged : repo.status.unstaged.filter((f) => f.status !== 'untracked'));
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

  // ---- Dragging files between the lists (pointer events: HTML drag and drop is taken over
  // by the window's file drop on Windows).
  type List = 'unstaged' | 'staged';
  type FileDrag = { paths: string[]; from: List; x0: number; y0: number; x: number; y: number; moved: boolean; over: List | null };
  let drag = $state<FileDrag | null>(null);
  let swallowClick = false;

  function dragStart(files: StatusFile[], from: List, e: PointerEvent) {
    if (e.button !== 0 || e.shiftKey || e.metaKey || e.ctrlKey || e.altKey || repo.busy) return;
    // Conflicts are resolved, not staged by dragging.
    const movable = from === 'unstaged' ? files.filter((f) => f.status !== 'conflicted') : files;
    if (!movable.length) return;
    drag = { paths: paths(movable), from, x0: e.clientX, y0: e.clientY, x: e.clientX, y: e.clientY, moved: false, over: null };
    window.addEventListener('pointermove', dragMove);
    window.addEventListener('pointerup', dragEnd, { once: true });
    window.addEventListener('keydown', dragKey);
  }

  function dragMove(e: PointerEvent) {
    if (!drag) return;
    drag.x = e.clientX;
    drag.y = e.clientY;
    if (!drag.moved && Math.hypot(e.clientX - drag.x0, e.clientY - drag.y0) < 5) return;
    drag.moved = true;
    const zone = document.elementFromPoint(e.clientX, e.clientY)?.closest<HTMLElement>('[data-drop]')?.dataset.drop as List | undefined;
    drag.over = zone && zone !== drag.from ? zone : null;
  }

  function dragStop() {
    window.removeEventListener('pointermove', dragMove);
    window.removeEventListener('pointerup', dragEnd);
    window.removeEventListener('keydown', dragKey);
    drag = null;
  }

  function dragEnd() {
    const d = drag;
    dragStop();
    if (!d?.moved) return;
    swallowClick = true;
    setTimeout(() => (swallowClick = false));
    if (d.over === 'staged') void repo.stage(d.paths);
    else if (d.over === 'unstaged') void repo.unstage(d.paths);
  }

  function dragKey(e: KeyboardEvent) {
    if (e.key === 'Escape') dragStop();
  }

  $effect(() => dragStop);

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
    const locks = f.status === 'untracked' ? [] : lfsLockEntries(repo, f.path);
    if (locks.length) entries.push('separator', ...locks);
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
    ondrag={(fs: StatusFile[], e: PointerEvent) => dragStart(fs, isStaged ? 'staged' : 'unstaged', e)}
    {mode}
  >
    {#snippet badge(f: StatusFile)}<StatusBadge status={f.status} />{/snippet}
  </FileList>
{/snippet}

{#if drag?.moved}
  <div class="drag-label" style:left="{drag.x + 12}px" style:top="{drag.y + 10}px">
    {drag.paths.length === 1 ? drag.paths[0].slice(drag.paths[0].lastIndexOf('/') + 1) : `${drag.paths.length} files`}
    <span class="drag-hint">{drag.over === 'staged' ? 'Stage' : drag.over === 'unstaged' ? 'Unstage' : ''}</span>
  </div>
{/if}

<div class="local" class:dragging={drag?.moved} onclickcapture={(e) => swallowClick && (e.stopPropagation(), e.preventDefault())} role="presentation">
  <div class="column" style:width="{panes.changesList}px" bind:clientHeight={column}>
    {#if repo.caseProblems}
      {@const cp = repo.caseProblems}
      <div class="case-note" role="status">
        <TriangleAlert size={14} strokeWidth={1.8} />
        <div>
          {#if cp.renamed.length}
            <p>
              {cp.renamed.length === 1 ? `“${cp.renamed[0].path}” was renamed to “${cp.renamed[0].disk}”` : `${cp.renamed.length} files were renamed`} only in case. This disk ignores case, so git doesn't see the change.
            </p>
            <button class="btn small" disabled={repo.busy} title={cp.renamed.map((r) => `${r.path} → ${r.disk}`).join('\n')} onclick={() => repo.recordCaseRenames(cp.renamed)}
              >Stage the New {cp.renamed.length === 1 ? 'Name' : 'Names'}</button
            >
          {/if}
          {#if cp.clashes.length}
            <p title={cp.clashes.map((g) => g.join(', ')).join('\n')}>
              {cp.clashes.length === 1 ? `“${cp.clashes[0].join('” and “')}” differ` : `${cp.clashes.length} groups of files differ`} only in case, and this disk can hold only one of each, so one always shows as changed. Rename or delete one of them (git mv or git rm --cached), or on a disk that tells case apart.
            </p>
          {/if}
        </div>
      </div>
    {/if}
    <section style:flex="{panes.unstagedShare} 1 0" data-drop="unstaged" class:drop={drag?.over === 'unstaged'}>
      <div class="head">
        <span class="title">Unstaged Files</span>
        <span class="count">{unstaged.length.toLocaleString()}</span>
        {#if !changesPrefs.showUntracked && untrackedCount}
          <span class="count untracked" title="{untrackedCount.toLocaleString()} untracked files are hidden">+{untrackedCount.toLocaleString()} untracked</span>
        {/if}
        <span class="grow"></span>
        <button
          class="icon-toggle"
          class:off={!changesPrefs.showUntracked}
          title={changesPrefs.showUntracked ? 'Hide Untracked Files' : `Show Untracked Files${untrackedCount ? ` (${untrackedCount.toLocaleString()} hidden)` : ''}`}
          aria-pressed={!changesPrefs.showUntracked}
          onclick={() => setShowUntracked(!changesPrefs.showUntracked)}
          >{#if changesPrefs.showUntracked}<Eye size={14} strokeWidth={1.7} />{:else}<EyeOff size={14} strokeWidth={1.7} />{/if}</button
        >
        <ViewToggle bind:mode />
        <button
          class="btn small all"
          disabled={!unstaged.length || repo.busy}
          onclick={() => discard(unstaged.filter((f) => f.status !== 'conflicted'))}
          aria-label="Discard All…"
          title="Discard all unstaged changes"><Trash2 size={13} strokeWidth={1.8} /><span class="label">Discard All…</span></button
        >
        <button
          class="btn small all"
          disabled={!unstaged.length || repo.busy}
          onclick={() => repo.stage(paths(unstaged.filter((f) => f.status !== 'conflicted')))}
          aria-label="Stage All"
          title="Stage every file except unresolved conflicts"><Plus size={13} strokeWidth={1.8} /><span class="label">Stage All</span></button
        >
      </div>
      <div class="files">
        {#if unstaged.length}{@render list(unstaged, false)}{:else}<p class="empty">{untrackedCount && !changesPrefs.showUntracked ? 'Only untracked files (hidden)' : 'No unstaged changes'}</p>{/if}
      </div>
    </section>
    <Splitter
      axis="y"
      size={panes.unstagedShare * column}
      min={60}
      max={Math.max(60, column - 260)}
      onchange={(s) => setPane('unstagedShare', Math.min(0.9, Math.max(0.1, s / Math.max(1, column))))}
    />
    <section style:flex="{1 - panes.unstagedShare} 1 0" data-drop="staged" class:drop={drag?.over === 'staged'}>
      <div class="head short">
        <span class="title">Staged Files</span>
        <span class="count">{staged.length.toLocaleString()}</span>
        <span class="grow"></span>
        <button
          class="btn small all"
          disabled={!staged.length || repo.busy}
          onclick={() => repo.unstage(paths(staged))}
          aria-label="Unstage All"
          title="Unstage every file"><Minus size={13} strokeWidth={1.8} /><span class="label">Unstage All</span></button
        >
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
  .icon-toggle {
    display: flex;
    padding: 3px;
    color: var(--fg-muted);
    background: none;
    border: none;
    border-radius: 5px;
  }
  .icon-toggle:hover {
    color: var(--fg);
    background: var(--bg-hover);
  }
  .icon-toggle.off {
    color: var(--accent);
  }
  .local {
    height: 100%;
    display: flex;
  }
  .dragging,
  .dragging :global(*) {
    cursor: grabbing !important;
  }
  section.drop {
    border-radius: 6px;
    box-shadow: inset 0 0 0 2px var(--accent);
    background: color-mix(in srgb, var(--accent) 7%, transparent);
  }
  .drag-label {
    position: fixed;
    z-index: 100;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 3px 8px;
    font-size: 12px;
    color: var(--fg);
    background: var(--bg-elevated);
    border: 1px solid var(--border);
    border-radius: 6px;
    box-shadow: 0 4px 12px rgb(0 0 0 / 0.18);
    pointer-events: none;
    white-space: nowrap;
  }
  .drag-hint {
    color: var(--accent);
    font-weight: 500;
  }
  .column {
    flex: none;
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .case-note {
    flex: none;
    display: flex;
    gap: 8px;
    padding: 8px 12px;
    border-bottom: 1px solid var(--border);
    background: color-mix(in srgb, var(--warning) 10%, transparent);
    font-size: 12px;
    line-height: 1.4;
  }
  .case-note :global(svg) {
    flex: none;
    margin-top: 2px;
    color: var(--warning);
  }
  .case-note p {
    margin: 0 0 6px;
  }
  .case-note p:last-child {
    margin-bottom: 0;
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
    /* The buttons below fit the column: icons only when it's narrow, with labels when there's room. */
    container-type: inline-size;
  }
  .title {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    font-weight: 600;
  }
  .all {
    flex: none;
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 0 6px;
  }
  .all :global(svg) {
    flex: none;
  }
  /* Narrow by default (also where container queries aren't supported): icon only, and the
     hidden-untracked note is left to its tooltip on the eye button. */
  .all .label,
  .untracked {
    display: none;
  }
  /* Staged Files has one button, so its label fits much sooner. */
  @container (min-width: 230px) {
    .short .all {
      padding: 0 8px 0 6px;
    }
    .short .all .label {
      display: inline;
    }
  }
  @container (min-width: 440px) {
    .all {
      padding: 0 8px 0 6px;
    }
    .all .label,
    .untracked {
      display: inline;
    }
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
