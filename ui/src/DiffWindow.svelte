<script lang="ts">
  // A window showing one file's diff (opened from the diff viewer's "Open in New Window").
  import DiffView from './lib/diff/DiffView.svelte';
  import type { DiffWindowParams } from './lib/diff/window';
  import ToolFrame from './lib/tools/ToolFrame.svelte';

  let { params }: { params: DiffWindowParams } = $props();
</script>

<ToolFrame>
  <DiffView target={params.target} file={params.file} detached />
</ToolFrame>
