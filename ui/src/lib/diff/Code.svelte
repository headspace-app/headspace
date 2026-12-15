<script lang="ts">
  // Line text with changed words highlighted.
  import { segments } from './split';

  let { text, changes }: { text: string; changes: [number, number][] } = $props();
</script>

{#each segments(text, changes) as s, i (i)}{#if s.changed}<mark>{s.text}</mark>{:else}{s.text}{/if}{/each}

<style>
  mark {
    color: inherit;
    background: var(--word);
    border-radius: 2px;
  }
</style>
