<script lang="ts">
  // Quick Launch (⌘P / Ctrl+P): one field to find and run anything: commands, repositories,
  // workspaces, and in an open repository its branches, tags, files and commits (subject, author or
  // SHA). Arrow keys move, Enter runs, Escape closes.
  import { File, GitBranch, GitCommitHorizontal, Command as CommandIcon, FolderGit2, Layers, Tag } from '@lucide/svelte';
  import type { Component } from 'svelte';
  import { displayAccelerator } from '../accelerator';
  import { acceleratorOf, COMMANDS } from '../commands';
  import { relativeTime, shortSha } from '../format';
  import * as ipc from '../ipc';
  import { baseName } from '../manager/actions';
  import * as actions from '../repo/actions';
  import type { RepoTab } from '../repo/repo.svelte';
  import { tabs } from '../tabs.svelte';
  import { workspace } from '../workspace.svelte';
  import { fuzzy, highlight } from './fuzzy';

  let { open = $bindable(false), repo, onrun }: { open: boolean; repo: RepoTab | null; onrun: (id: string) => void } = $props();

  interface Item {
    key: string;
    group: string;
    icon: Component;
    label: string;
    detail?: string;
    hint?: string;
    /** Matched against the query (defaults to the label). */
    text?: string;
    run: () => void;
  }

  const LIMITS: Record<string, number> = { Commands: 8, Repositories: 6, Workspaces: 5, Branches: 8, Tags: 5, Files: 10, Commits: 8 };
  const ORDER = ['Commands', 'Repositories', 'Workspaces', 'Branches', 'Tags', 'Files', 'Commits'];

  let dialog: HTMLDialogElement;
  let input = $state<HTMLInputElement>();
  let list = $state<HTMLDivElement>();
  let query = $state('');
  let active = $state(0);
  let files = $state<string[]>([]);
  let commits = $state<Item[]>([]);
  let searchTimer: ReturnType<typeof setTimeout> | undefined;

  $effect(() => {
    if (open && !dialog.open) {
      query = '';
      active = 0;
      commits = [];
      files = [];
      dialog.showModal();
      queueMicrotask(() => input?.focus());
      // The files at HEAD, for the Files group.
      const r = repo;
      if (r?.info.head.oid) {
        void ipc
          .repoTree(r.id, r.info.head.oid)
          .then((f) => r === repo && open && (files = f))
          .catch(() => {});
      }
    }
    if (!open && dialog.open) dialog.close();
  });

  function close() {
    open = false;
  }

  function run(item: Item) {
    close();
    // After the dialog is gone, so commands that open dialogs aren't blocked by it.
    setTimeout(item.run, 0);
  }

  // Commits: searched in Rust (subject, author, SHA) once the query is long enough.
  $effect(() => {
    const q = query.trim();
    const r = repo;
    clearTimeout(searchTimer);
    if (!r || q.length < 3) {
      commits = [];
      return;
    }
    searchTimer = setTimeout(async () => {
      try {
        const rows = (await ipc.repoSearch(r.id, q)).slice(0, LIMITS.Commits);
        const found = await Promise.all(rows.map((i) => r.rowAsync(i)));
        if (q !== query.trim()) return;
        commits = found.flatMap((c) =>
          c
            ? [
                {
                  key: `c:${c.oid}`,
                  group: 'Commits',
                  icon: GitCommitHorizontal,
                  label: c.summary,
                  detail: `${shortSha(c.oid)} · ${c.authorName} · ${relativeTime(c.time)}`,
                  run: () => {
                    r.view = 'commits';
                    void r.selectOid(c.oid);
                  },
                },
              ]
            : [],
        );
      } catch {
        commits = [];
      }
    }, 150);
  });

  const sources = $derived.by((): Item[] => {
    const out: Item[] = [];
    for (const c of COMMANDS) {
      if (c.id === 'quick-launch') continue;
      const accel = acceleratorOf(c.id);
      out.push({ key: `cmd:${c.id}`, group: 'Commands', icon: CommandIcon, label: c.label.replace(/…$/, ''), hint: accel ? displayAccelerator(accel) : undefined, run: () => onrun(c.id) });
    }
    const paths = new Set<string>([...tabs.repos.map((r) => r.info.path), ...workspace.library.repos.map((r) => r.path), ...workspace.recent]);
    for (const p of paths) {
      const isOpen = tabs.repos.some((r) => r.info.path === p);
      out.push({ key: `repo:${p}`, group: 'Repositories', icon: FolderGit2, label: baseName(p), detail: p, hint: isOpen ? 'open' : undefined, text: baseName(p), run: () => void workspace.openRepository(p) });
    }
    if (workspace.workspaces.length > 1) {
      for (const w of workspace.workspaces) {
        const here = w.id === workspace.current;
        out.push({ key: `ws:${w.id}`, group: 'Workspaces', icon: Layers, label: w.name, hint: here ? 'current' : 'switch', run: () => void workspace.switchWorkspace(w.id) });
      }
    }
    const r = repo;
    if (r?.refs) {
      for (const b of r.refs.branches) {
        out.push({ key: `b:${b.name}`, group: 'Branches', icon: GitBranch, label: b.name, hint: b.isHead ? 'current' : 'check out', run: () => void (b.isHead ? r.selectOid(b.oid) : actions.checkout(r, b.name)) });
      }
      for (const rem of r.refs.remotes) {
        for (const b of rem.branches) {
          if (b.name === 'HEAD') continue;
          out.push({ key: `rb:${b.fullName}`, group: 'Branches', icon: GitBranch, label: b.fullName, hint: 'check out', run: () => void actions.checkoutRemote(r, b) });
        }
      }
      for (const t of r.refs.tags) {
        out.push({ key: `t:${t.name}`, group: 'Tags', icon: Tag, label: t.name, hint: 'show', run: () => ((r.view = 'commits'), void r.selectOid(t.oid)) });
      }
    }
    if (r) {
      for (const f of files) {
        out.push({
          key: `f:${f}`,
          group: 'Files',
          icon: File,
          label: f.slice(f.lastIndexOf('/') + 1),
          detail: f.includes('/') ? f.slice(0, f.lastIndexOf('/')) : undefined,
          text: f,
          run: () => {
            r.view = 'tree';
            r.selectedOid = null;
            r.revealFile = f;
          },
        });
      }
    }
    return out;
  });

  /** Matching items, best first within each group, groups in a fixed order. */
  const results = $derived.by(() => {
    const q = query.trim();
    const scored = sources
      .map((item) => ({ item, m: fuzzy(q, item.text ?? item.label) }))
      .filter((x) => x.m !== null);
    // With no query: commands and repositories only (files and refs are too many).
    const shown = q ? scored : scored.filter((x) => x.item.group === 'Commands' || x.item.group === 'Repositories');
    const groups = new Map<string, { item: Item; indices: number[] }[]>();
    for (const g of ORDER) groups.set(g, []);
    for (const { item, m } of shown.sort((a, b) => b.m!.score - a.m!.score)) {
      const g = groups.get(item.group)!;
      if (g.length < LIMITS[item.group]) g.push({ item, indices: item.text && item.text !== item.label ? labelIndices(item, m!.indices) : m!.indices });
    }
    groups.set('Commits', commits.map((item) => ({ item, indices: [] })));
    return [...groups].filter(([, items]) => items.length);
  });

  /** Highlight positions in the label when matching was on a longer text (a file's path). */
  function labelIndices(item: Item, indices: number[]): number[] {
    const offset = (item.text ?? '').length - item.label.length;
    return item.text?.endsWith(item.label) ? indices.filter((i) => i >= offset).map((i) => i - offset) : [];
  }

  const flat = $derived(results.flatMap(([, items]) => items.map((x) => x.item)));

  $effect(() => {
    void query;
    active = 0;
  });

  function onKey(e: KeyboardEvent) {
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      if (!flat.length) return;
      active = (active + (e.key === 'ArrowDown' ? 1 : flat.length - 1)) % flat.length;
      list?.querySelector(`[data-index="${active}"]`)?.scrollIntoView({ block: 'nearest' });
    } else if (e.key === 'Enter') {
      e.preventDefault();
      const item = flat[active];
      if (item) run(item);
    }
  }
</script>

<dialog bind:this={dialog} onclose={close} onclick={(e) => e.target === dialog && close()} aria-label="Quick Launch">
  <input
    bind:this={input}
    bind:value={query}
    onkeydown={onKey}
    type="text"
    placeholder={repo ? 'Commands, repositories, branches, files, commits…' : 'Commands and repositories…'}
    spellcheck="false"
    autocomplete="off"
    role="combobox"
    aria-expanded="true"
    aria-controls="quick-results"
    aria-activedescendant={flat.length ? `quick-${active}` : undefined}
  />
  <div class="results" id="quick-results" role="listbox" bind:this={list}>
    {#each results as [group, items] (group)}
      <div class="group">{group}</div>
      {#each items as { item, indices } (item.key)}
        {@const index = flat.indexOf(item)}
        {@const Icon = item.icon}
        <button
          id="quick-{index}"
          data-index={index}
          class="item"
          class:on={index === active}
          role="option"
          aria-selected={index === active}
          tabindex="-1"
          onmousemove={() => (active = index)}
          onclick={() => run(item)}
        >
          <Icon size={14} strokeWidth={1.7} />
          <span class="label">{#each highlight(item.label, indices) as part, k (k)}{#if part.on}<mark>{part.text}</mark>{:else}{part.text}{/if}{/each}</span>
          {#if item.detail}<span class="detail">{item.detail}</span>{/if}
          {#if item.hint}<span class="hint">{item.hint}</span>{/if}
        </button>
      {/each}
    {:else}
      <p class="none">{query.trim() ? 'Nothing matches.' : 'Type to search.'}</p>
    {/each}
  </div>
</dialog>

<style>
  dialog {
    width: min(640px, calc(100vw - 80px));
    margin: 12vh auto auto;
    padding: 0;
    color: var(--fg);
    background: var(--bg-elevated);
    border: 1px solid var(--border);
    border-radius: 10px;
    box-shadow: 0 16px 48px rgba(0, 0, 0, 0.3);
    overflow: hidden;
  }
  dialog::backdrop {
    background: rgba(0, 0, 0, 0.15);
  }
  input {
    width: 100%;
    height: 44px;
    padding: 0 16px;
    font: inherit;
    font-size: 15px;
    color: var(--fg);
    background: none;
    border: none;
    border-bottom: 1px solid var(--border);
    outline: none;
  }
  .results {
    max-height: min(420px, 60vh);
    overflow: auto;
    padding: 4px 6px 8px;
  }
  .group {
    padding: 8px 10px 3px;
    font-size: 11px;
    font-weight: 600;
    color: var(--fg-muted);
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }
  .item {
    display: flex;
    align-items: center;
    gap: 9px;
    width: 100%;
    height: 30px;
    padding: 0 10px;
    font: inherit;
    color: var(--fg);
    text-align: left;
    background: none;
    border: none;
    border-radius: 6px;
  }
  .item.on {
    color: var(--selection-fg);
    background: var(--selection);
  }
  .label {
    flex: none;
    max-width: 60%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  mark {
    color: inherit;
    font-weight: 700;
    background: none;
  }
  .detail {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 12px;
    color: var(--fg-muted);
  }
  .item.on .detail,
  .item.on .hint {
    color: inherit;
    opacity: 0.8;
  }
  .hint {
    flex: none;
    margin-left: auto;
    font-size: 11.5px;
    color: var(--fg-faint);
  }
  .none {
    margin: 0;
    padding: 14px 10px;
    color: var(--fg-muted);
  }
</style>
