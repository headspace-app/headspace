<script lang="ts">
  // Settings that belong together: rows in one box, with an optional title over it and an
  // explanation under it.
  import type { Snippet } from 'svelte';

  let { title, note, children }: { title?: string; note?: string; children: Snippet } = $props();
</script>

<section>
  {#if title}<h3>{title}</h3>{/if}
  <div class="box">{@render children()}</div>
  {#if note}<p>{note}</p>{/if}
</section>

<style>
  section {
    margin-bottom: 22px;
  }
  h3 {
    margin: 0 0 7px 2px;
    font-size: 12px;
    font-weight: 600;
    color: var(--fg-muted);
  }
  .box {
    background: var(--bg-elevated);
    border: 1px solid var(--border);
    border-radius: 10px;
  }
  .box > :global(* + *) {
    border-top: 1px solid var(--border);
  }
  p {
    margin: 7px 2px 0;
    font-size: 12px;
    color: var(--fg-muted);
  }
</style>
