<script lang="ts">
  // A comment's text as Markdown (plain text with links until it is rendered, or if that
  // fails). Relative links resolve against `files` (the pull request's head commit).
  import { markdownRender } from '../ipc';
  import Markdown from '../ui/Markdown.svelte';
  import Linked from './Linked.svelte';

  let { text, files, issues }: { text: string; files: string; issues: string } = $props();

  let html = $state<string | null>(null);
  $effect(() => {
    const t = text.trim();
    let stale = false;
    html = null;
    if (t)
      markdownRender(t, files)
        .then((h) => !stale && (html = h))
        .catch(() => {});
    return () => (stale = true);
  });
</script>

{#if html !== null}<Markdown {html} />{:else}<div class="plain selectable"><Linked text={text.trim()} {issues} /></div>{/if}

<style>
  .plain {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
</style>
