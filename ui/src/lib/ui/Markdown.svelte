<script lang="ts">
  // HTML from the Markdown renderer in Rust (raw HTML dropped, only web and #anchor links,
  // images as their description). Links open in the browser; #anchors scroll here.
  import { openUrl } from '../ipc';

  let { html }: { html: string } = $props();
  let root = $state<HTMLDivElement>();

  function click(e: MouseEvent) {
    const a = (e.target as HTMLElement).closest('a');
    if (!a) return;
    e.preventDefault();
    const href = a.getAttribute('href') ?? '';
    if (href.startsWith('#')) {
      const id = decodeURIComponent(href.slice(1));
      root?.querySelector(`[id="${CSS.escape(id)}"]`)?.scrollIntoView({ block: 'start' });
    } else if (href) {
      void openUrl(href).catch(() => {});
    }
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="markdown selectable" bind:this={root} onclick={click}>
  <!-- eslint-disable-next-line svelte/no-at-html-tags -- rendered and made safe in Rust -->
  {@html html}
</div>

<style>
  .markdown {
    line-height: 1.55;
    overflow-wrap: anywhere;
  }
  .markdown :global(h1),
  .markdown :global(h2) {
    padding-bottom: 6px;
    border-bottom: 1px solid var(--border);
  }
  .markdown :global(h1) {
    font-size: 22px;
  }
  .markdown :global(h2) {
    font-size: 18px;
  }
  .markdown :global(h3) {
    font-size: 15px;
  }
  .markdown :global(:is(h1, h2, h3, h4)) {
    margin: 20px 0 10px;
  }
  .markdown :global(:is(h1, h2, h3, h4):first-child) {
    margin-top: 0;
  }
  .markdown :global(p),
  .markdown :global(ul),
  .markdown :global(ol),
  .markdown :global(pre),
  .markdown :global(table),
  .markdown :global(blockquote) {
    margin: 0 0 12px;
  }
  .markdown :global(a) {
    color: var(--accent);
    text-decoration: none;
  }
  .markdown :global(a:hover) {
    text-decoration: underline;
  }
  .markdown :global(code) {
    padding: 1px 5px;
    font: 0.9em var(--font-mono);
    background: var(--bg-chip);
    border-radius: 4px;
  }
  .markdown :global(pre) {
    padding: 10px 12px;
    overflow: auto;
    font: 12px/1.5 var(--font-mono);
    background: var(--bg-chip);
    border: 1px solid var(--border);
    border-radius: 6px;
  }
  .markdown :global(pre code) {
    padding: 0;
    background: none;
  }
  .markdown :global(blockquote) {
    padding: 0 12px;
    color: var(--fg-muted);
    border-left: 3px solid var(--border-strong);
  }
  .markdown :global(table) {
    border-collapse: collapse;
  }
  .markdown :global(th),
  .markdown :global(td) {
    padding: 4px 10px;
    border: 1px solid var(--border);
  }
  .markdown :global(hr) {
    border: none;
    border-top: 1px solid var(--border);
  }
  .markdown :global(.md-image) {
    display: inline-block;
    padding: 0 6px;
    font-size: 12px;
    color: var(--fg-muted);
    background: var(--bg-chip);
    border: 1px dashed var(--border-strong);
    border-radius: 4px;
  }
  .markdown :global(.md-image:empty::before) {
    content: 'image';
  }
</style>
