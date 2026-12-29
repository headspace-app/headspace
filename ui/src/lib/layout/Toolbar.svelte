<script lang="ts">
  // The toolbar over the content, the window's only bar: the repository and its branch, then
  // progress, the git actions, a More menu for everything used less, and the commit search.
  // While the sidebar is hidden it starts with what is over the sidebar otherwise (`lead`).
  // A Repository Manager tab has only the title and the More menu; the git actions are
  // disabled while a git operation runs.
  import { Archive, ArrowDown, ArrowUp, CircleArrowDown, Ellipsis, LoaderCircle, Plus, RefreshCw } from '@lucide/svelte';
  import type { Snippet } from 'svelte';
  import { withShortcut } from '../accelerator';
  import { acceleratorOf, COMMANDS } from '../commands';
  import { workspaceEntries } from '../manager/workspaces';
  import { isMac } from '../platform';
  import CommitSearch from '../repo/CommitSearch.svelte';
  import { flowMenuEntries, lfsMenuEntries } from '../repo/linked';
  import type { RepoTab } from '../repo/repo.svelte';
  import { settings } from '../settings.svelte';
  import { popup, type MenuEntry } from '../ui/menu';
  import { updates } from '../updates.svelte';
  import { workspace } from '../workspace.svelte';
  import BranchSwitcher from './BranchSwitcher.svelte';
  import WindowControls from './WindowControls.svelte';

  interface Props {
    repo: RepoTab | null;
    /** Runs a command (see commands.ts). */
    oncommand: (id: string) => void;
    /** Shown first while the sidebar is hidden. */
    lead: Snippet | null;
  }
  let { repo, oncommand, lead }: Props = $props();

  const idle = $derived(!!repo && !repo.busy);
  const head = $derived(repo?.info.head);
  const title = (text: string, id: string) => withShortcut(text, acceleratorOf(id));

  function command(id: string, enabled = true): MenuEntry {
    const label = COMMANDS.find((c) => c.id === id)!.label;
    return { label, enabled, accelerator: acceleratorOf(id), action: () => oncommand(id) };
  }

  function more(e: MouseEvent) {
    const box = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const entries: MenuEntry[] = [];
    if (repo) {
      const where = settings.current.appearance.commit_details;
      const place = (to: typeof where) => () => void settings.setCommitDetails(to).catch((err) => (workspace.message = `Could not save settings: ${err}`));
      entries.push(
        command('sync', idle),
        { label: 'Git Flow', items: flowMenuEntries(repo) },
        // In the sidebar too, once the repository uses it.
        { label: 'Git LFS', items: lfsMenuEntries(repo) },
        command('new-pull-request', idle),
        command('open-terminal', idle),
        'separator',
        { label: 'Commit Details on the Right', checked: where === 'right', action: place('right') },
        { label: 'Commit Details Below', checked: where === 'below', action: place('below') },
        'separator',
      );
    }
    entries.push(
      command('new-tab'),
      { label: `Workspace: ${workspace.currentName}`, items: workspaceEntries() },
      'separator',
      command('quick-launch'),
      command('settings'),
    );
    void popup(entries, { x: box.left, y: box.bottom + 4 });
  }
</script>

<header class="toolbar" class:windowed={!isMac} data-tauri-drag-region>
  {#if lead}{@render lead()}{/if}
  <BranchSwitcher {repo} onopenother={() => oncommand('new-tab')} />

  <div class="spacer" data-tauri-drag-region>
    {#if repo?.busy}
      <span class="progress" title={repo.progress ?? 'Working…'}>
        <LoaderCircle size={15} class="spin" />
        {#if repo.progress}<span class="progress-text">{repo.progress}</span>{/if}
        {#if repo.cancellable}<button class="btn small" onclick={() => repo?.cancel()}>Cancel</button>{/if}
      </span>
    {/if}
  </div>

  {#if updates.status === 'available' || updates.status === 'ready'}
    <button class="update" onclick={() => (updates.dialogOpen = true)} title="Headspace {updates.version} is available">
      <CircleArrowDown size={14} strokeWidth={1.8} />
      <span>{updates.status === 'ready' ? 'Restart to Update' : 'Update'}</span>
    </button>
  {/if}

  {#if repo}
    <div class="tool-group">
      <button class="tool" disabled={!idle} title={title('Fetch from remotes', 'fetch')} aria-label="Fetch" onclick={() => oncommand('fetch')}><RefreshCw size={15} strokeWidth={1.8} /></button>
      <button class="tool" disabled={!idle} title={title('Pull into the current branch', 'pull')} aria-label="Pull" onclick={() => oncommand('pull')}
        ><ArrowDown size={15} strokeWidth={1.8} /><span class="text">Pull</span>{#if head?.behind}<span class="n">{head.behind}</span>{/if}</button
      >
      <button class="tool" disabled={!idle} title={title('Push the current branch', 'push')} aria-label="Push" onclick={() => oncommand('push')}
        ><ArrowUp size={15} strokeWidth={1.8} /><span class="text">Push</span>{#if head?.ahead}<span class="n">{head.ahead}</span>{/if}</button
      >
    </div>
  {/if}
  <div class="icons">
    {#if repo}
      <button class="tool" disabled={!idle} title={title('Stash local changes', 'stash')} aria-label="Stash" onclick={() => oncommand('stash')}><Archive size={16} strokeWidth={1.7} /></button>
      <button class="tool" disabled={!idle} title={title('New branch', 'new-branch')} aria-label="New branch" onclick={() => oncommand('new-branch')}><Plus size={17} strokeWidth={1.7} /></button>
    {/if}
    <button class="tool" title="More" aria-label="More" aria-haspopup="menu" onclick={more}><Ellipsis size={16} strokeWidth={1.8} /></button>
  </div>
  <!-- Local Changes has no commits to search. -->
  {#if repo && repo.view !== 'changes'}<CommitSearch {repo} />{/if}
  {#if !isMac}<WindowControls />{/if}
</header>

<style>
  .toolbar {
    flex: none;
    display: flex;
    align-items: center;
    gap: 10px;
    height: 52px;
    padding: 0 14px 0 12px;
    background: var(--bg);
    border-bottom: 1px solid var(--border);
    box-sizing: border-box;
  }
  /* The window buttons reach the corner. */
  .windowed {
    padding-right: 0;
  }
  .icons {
    flex: none;
    display: flex;
    gap: 2px;
  }
  .n {
    font-size: 12px;
    font-weight: 600;
    color: var(--accent);
    font-variant-numeric: tabular-nums;
  }
  .spacer {
    flex: 1;
    min-width: 0;
    align-self: stretch;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--fg-muted);
  }
  .progress {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    max-width: 100%;
    font-size: 12px;
  }
  .progress :global(.spin) {
    flex: none;
    animation: spin 1s linear infinite;
  }
  .progress .btn {
    flex: none;
  }
  .progress-text {
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
    font-variant-numeric: tabular-nums;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  .update {
    flex: none;
    display: flex;
    align-items: center;
    gap: 5px;
    height: 26px;
    padding: 0 10px;
    font: inherit;
    font-size: 12px;
    font-weight: 600;
    color: #fff;
    background: var(--accent);
    border: none;
    border-radius: 13px;
  }
  .update:hover {
    background: var(--accent-hover);
  }
  /* Narrow windows: drop labels before anything overflows. */
  @media (max-width: 1040px) {
    .text {
      display: none;
    }
  }
</style>
