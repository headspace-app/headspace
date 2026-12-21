<script lang="ts">
  // Text with its web links and #123 references clickable (opened in the browser). The
  // text is shown as written: no Markdown or HTML is interpreted.
  import { openUrl } from '../ipc';
  import { linkify } from './pulls';

  /** `issues`: where `#123` points (see `issuesBase`). */
  let { text, issues = null }: { text: string; issues?: string | null } = $props();
  const parts = $derived(linkify(text, issues));
</script>

{#each parts as p, i (i)}{#if p.url}<a
      href={p.url}
      title={p.url}
      onclick={(e) => {
        e.preventDefault();
        void openUrl(p.url!).catch(() => {});
      }}>{p.text}</a
    >{:else}{p.text}{/if}{/each}

<style>
  a {
    color: var(--accent);
    text-decoration: none;
  }
  a:hover {
    text-decoration: underline;
  }
</style>
