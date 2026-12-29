<script lang="ts">
  // The repository tabs, a slim row under the toolbar, shown only with two or more tabs (see
  // App.svelte); `+` opens a Repository Manager tab. Tabs reorder by dragging, with Alt+Shift+Left/Right, or
  // from their right-click menu.
  import { LayoutGrid, Plus, X } from '@lucide/svelte';
  import { withShortcut } from '../accelerator';
  import { acceleratorOf } from '../commands';
  import { tabTitle, type Tab, type Tabs } from '../tabs.svelte';
  import { tick } from 'svelte';
  import { popup } from '../ui/menu';

  let {
    tabs,
    onclose,
    onchange,
  }: { tabs: Tabs; onclose: (id: number) => void; onchange: () => void } = $props();

  function activate(id: number) {
    tabs.activate(id);
    onchange();
  }

  // ---- Reordering: drag a tab, Alt+Shift+Left/Right on a focused one, or its menu.
  // While dragging, the tab follows the pointer and a marker shows where it will land;
  // the move happens once, on release, and the tabs slide into place.

  let strip = $state<HTMLDivElement>();
  let announcement = $state('');
  let drag: {
    id: number;
    pointer: number;
    el: HTMLElement;
    startX: number;
    moving: boolean;
    /** Position the tab would take if dropped now. */
    to: number;
  } | null = null;

  const reducedMotion = () => matchMedia('(prefers-reduced-motion: reduce)').matches;
  const tabEls = () => [...(strip?.querySelectorAll<HTMLElement>(':scope > .tab') ?? [])];

  function announce(text: string) {
    // Cleared first, so the same text twice is still read.
    announcement = '';
    setTimeout(() => (announcement = text), 100);
  }

  /** Move a tab, sliding every tab from where it was (FLIP). */
  async function moveTab(id: number, to: number, from?: Map<number, DOMRect>) {
    const index = tabs.list.findIndex((t) => t.id === id);
    if (index < 0 || to === index || to < 0 || to >= tabs.list.length) return false;
    const before = from ?? new Map(tabs.list.map((t, i) => [t.id, tabEls()[i].getBoundingClientRect()]));
    tabs.move(id, to);
    await tick();
    if (!reducedMotion())
      tabs.list.forEach((t, i) => {
        const el = tabEls()[i];
        const old = before.get(t.id);
        const dx = old ? old.left - el.getBoundingClientRect().left : 0;
        if (dx) el.animate([{ translate: `${dx}px 0` }, { translate: '0 0' }], { duration: 160, easing: 'ease-out' });
      });
    const tab = tabs.list[to];
    announce(`${tabTitle(tab)} moved to position ${to + 1} of ${tabs.list.length}.`);
    onchange();
    return true;
  }

  function pointerdown(e: PointerEvent, id: number) {
    if (e.button !== 0 || drag) return;
    const el = e.currentTarget as HTMLElement;
    el.setPointerCapture(e.pointerId);
    drag = { id, pointer: e.pointerId, el, startX: e.clientX, moving: false, to: tabs.list.findIndex((t) => t.id === id) };
  }

  function pointermove(e: PointerEvent) {
    if (!drag || e.pointerId !== drag.pointer || !strip) return;
    const dx = e.clientX - drag.startX;
    if (!drag.moving) {
      if (Math.abs(dx) < 5) return;
      drag.moving = true;
      document.documentElement.classList.add('tab-dragging');
      drag.el.classList.add('lifted');
    }
    drag.el.style.translate = `${dx}px 0`;
    // The drop spot from layout (offsetLeft ignores the lifted tab's translate): before
    // the first other tab whose middle is past the pointer, or at the end.
    const box = strip.getBoundingClientRect();
    const x = Math.min(Math.max(e.clientX, box.left), box.right) - box.left - strip.clientLeft + strip.scrollLeft;
    const els = tabEls();
    const from = tabs.list.findIndex((t) => t.id === drag!.id);
    let before = els.findIndex((el, i) => i !== from && el.offsetLeft + el.offsetWidth / 2 > x);
    if (before < 0) before = els.length;
    drag.to = before > from ? before - 1 : before;
    // The marker: a line in the gap, or none when the tab would stay where it is.
    if (drag.to === from) {
      delete strip.dataset.drop;
    } else {
      const r = before < els.length ? els[before].getBoundingClientRect() : els[els.length - 1].getBoundingClientRect();
      strip.dataset.drop = '';
      strip.style.setProperty('--drop-x', `${(before < els.length ? r.left : r.right) - 1}px`);
      strip.style.setProperty('--drop-y', `${box.top}px`);
      strip.style.setProperty('--drop-h', `${box.height}px`);
    }
  }

  function endDrag(drop: boolean) {
    if (!drag) return;
    const { id, el, moving, to, pointer } = drag;
    drag = null;
    document.documentElement.classList.remove('tab-dragging');
    if (strip) delete strip.dataset.drop;
    if (el.hasPointerCapture(pointer)) el.releasePointerCapture(pointer);
    if (!moving) return;
    // Measured where it was let go, then back in the row.
    const rects = new Map(tabs.list.map((t, i) => [t.id, tabEls()[i].getBoundingClientRect()]));
    el.style.translate = '';
    el.classList.remove('lifted');
    const from = tabs.list.findIndex((t) => t.id === id);
    if (drop && to !== from) {
      void moveTab(id, to, rects);
      return;
    }
    // Dropped in place or cancelled: it slides back.
    const dx = (rects.get(id)?.left ?? 0) - el.getBoundingClientRect().left;
    if (dx && !reducedMotion()) el.animate([{ translate: `${dx}px 0` }, { translate: '0 0' }], { duration: 160, easing: 'ease-out' });
    if (!drop) announce('Move cancelled.');
  }

  function pointerup(e: PointerEvent) {
    if (drag && e.pointerId === drag.pointer) endDrag(true);
  }

  function pointercancel(e: PointerEvent) {
    if (drag && e.pointerId === drag.pointer) endDrag(false);
  }

  $effect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && drag?.moving) {
        e.preventDefault();
        e.stopPropagation();
        endDrag(false);
      }
    };
    window.addEventListener('keydown', onKey, true);
    return () => window.removeEventListener('keydown', onKey, true);
  });

  async function tabKeydown(e: KeyboardEvent, id: number) {
    if (e.key === 'Enter') return activate(id);
    if (!e.altKey || !e.shiftKey || (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight')) return;
    e.preventDefault();
    const i = tabs.list.findIndex((t) => t.id === id);
    if (await moveTab(id, i + (e.key === 'ArrowLeft' ? -1 : 1))) {
      const el = tabEls()[tabs.list.findIndex((t) => t.id === id)];
      el?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
      el?.focus({ preventScroll: true });
    }
  }

  function tabMenu(e: MouseEvent, id: number) {
    e.preventDefault();
    const i = tabs.list.findIndex((t) => t.id === id);
    void popup([
      { label: 'Move Left', enabled: i > 0, accelerator: 'Alt+Shift+Left', action: () => void moveTab(id, i - 1) },
      { label: 'Move Right', enabled: i < tabs.list.length - 1, accelerator: 'Alt+Shift+Right', action: () => void moveTab(id, i + 1) },
      'separator',
      { label: 'Close Tab', action: () => onclose(id) },
    ]);
  }

  function branchOf(tab: Tab): string | null {
    if (tab.kind !== 'repo') return null;
    const h = tab.repo.info.head;
    return h.detached ? (h.oid?.slice(0, 7) ?? null) : h.branch;
  }
</script>

<nav class="tabbar" aria-label="Tabs" data-tauri-drag-region>
  <div class="tabs" data-tauri-drag-region bind:this={strip}>
    {#each tabs.list as tab (tab.id)}
      {@const active = tab.id === tabs.activeId}
      {@const branch = branchOf(tab)}
      <div
        class="tab"
        class:active
        role="tab"
        tabindex="0"
        aria-selected={active}
        title={tab.kind === 'repo' ? `${tab.repo.info.path}${branch ? `\n${branch}` : ''}` : undefined}
        onmousedown={(e) => e.button === 0 && activate(tab.id)}
        onpointerdown={(e) => pointerdown(e, tab.id)}
        onpointermove={pointermove}
        onpointerup={pointerup}
        onpointercancel={pointercancel}
        onlostpointercapture={pointercancel}
        onkeydown={(e) => void tabKeydown(e, tab.id)}
        oncontextmenu={(e) => tabMenu(e, tab.id)}
        aria-keyshortcuts="Alt+Shift+ArrowLeft Alt+Shift+ArrowRight"
        onauxclick={(e) => e.button === 1 && onclose(tab.id)}
      >
        {#if tab.kind === 'manager'}<LayoutGrid size={13} strokeWidth={1.8} />{/if}
        <span class="title">{tabTitle(tab)}</span>
        <button
          class="close"
          title={withShortcut('Close Tab', acceleratorOf('close-tab'))}
          aria-label="Close {tabTitle(tab)}"
          onmousedown={(e) => e.stopPropagation()}
          onpointerdown={(e) => e.stopPropagation()}
          onclick={(e) => {
            e.stopPropagation();
            onclose(tab.id);
          }}><X size={12} /></button
        >
      </div>
    {/each}
    <button
      class="add"
      title={withShortcut('New Tab', acceleratorOf('new-tab'))}
      onclick={() => {
        tabs.openManager();
        onchange();
      }}><Plus size={15} /></button
    >
  </div>
  <p class="visually-hidden" role="status">{announcement}</p>
</nav>

<style>
  .tabbar {
    flex: none;
    display: flex;
    align-items: center;
    gap: 4px;
    height: 34px;
    padding: 0 10px;
    background: var(--bg);
    border-bottom: 1px solid var(--border);
    box-sizing: border-box;
  }
  .tabs {
    position: relative;
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 4px;
  }
  /* The tabs share the row; many of them shrink down to a few letters, so none is cut
     off. The active one keeps room for its name. */
  .tab {
    position: relative;
    flex: 1 1 0;
    min-width: 26px;
    height: 26px;
    overflow: hidden;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    padding: 0 7px;
    font-size: 12px;
    color: var(--fg-muted);
    border-radius: 6px;
    box-sizing: border-box;
    -webkit-user-select: none;
    user-select: none;
  }
  .tab :global(svg) {
    flex: none;
  }
  .tab:hover {
    color: var(--fg);
    background: var(--bg-hover);
  }
  .tab.active {
    min-width: 120px;
    font-weight: 600;
    color: var(--fg);
    background: var(--bg-active);
  }
  /* The dragged tab follows the pointer above the others, in its own slot. */
  .tab:global(.lifted) {
    z-index: 2;
    pointer-events: none;
    background: var(--bg-elevated);
    box-shadow: 0 4px 12px rgb(0 0 0 / 30%);
  }
  :global(html.tab-dragging),
  :global(html.tab-dragging *) {
    cursor: grabbing !important;
  }
  /* Where the tab will land. */
  .tabs:global([data-drop])::after {
    content: '';
    position: fixed;
    left: var(--drop-x);
    top: var(--drop-y);
    width: 2px;
    height: var(--drop-h);
    background: var(--accent);
    pointer-events: none;
    z-index: 3;
  }
  @media (forced-colors: active) {
    .tabs:global([data-drop])::after {
      background: Highlight;
    }
  }
  .visually-hidden {
    position: absolute;
    width: 1px;
    height: 1px;
    margin: 0;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
  .title {
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  /* At the tab's start, so the centered name doesn't move when it appears. */
  .close {
    position: absolute;
    left: 5px;
    display: flex;
    padding: 2px;
    color: var(--fg-muted);
    background: var(--bg-elevated);
    border: none;
    border-radius: 4px;
    opacity: 0;
  }
  .tab:hover .close,
  .tab:focus-within .close {
    opacity: 1;
  }
  .close:hover {
    color: var(--fg);
    box-shadow: 0 0 0 1px var(--border-strong);
  }
  .add {
    flex: none;
    width: 28px;
    height: 26px;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 0;
    color: var(--fg-muted);
    background: none;
    border: none;
    border-radius: 6px;
  }
  .add:hover {
    color: var(--fg);
    background: var(--bg-hover);
  }
</style>
