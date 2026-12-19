<script lang="ts">
  // A blame, file history or conflict resolver window.
  import BlameView from './lib/tools/BlameView.svelte';
  import FileHistoryView from './lib/tools/FileHistoryView.svelte';
  import MergeView from './lib/tools/MergeView.svelte';
  import ToolFrame from './lib/tools/ToolFrame.svelte';
  import type { ToolParams } from './lib/tools/windows';

  let { params }: { params: ToolParams } = $props();
</script>

<ToolFrame escape={params.tool !== 'merge'}>
  {#if params.tool === 'blame'}
    <BlameView repoId={params.repoId} path={params.path} rev={params.rev} />
  {:else if params.tool === 'history'}
    <FileHistoryView repoId={params.repoId} path={params.path} />
  {:else}
    <MergeView repoId={params.repoId} path={params.path} />
  {/if}
</ToolFrame>
