<script lang="ts">
  // A merge, rebase, cherry-pick or revert in progress: what is happening, how many
  // conflicts are left, and Continue / Skip / Abort.
  import { TriangleAlert } from '@lucide/svelte';
  import type { RepoTab } from '../repo/repo.svelte';
  import { confirmDanger } from '../ui/confirm';
  import { describeOperation } from './operation';

  let { repo }: { repo: RepoTab } = $props();

  const op = $derived(repo.operation!);
  const conflicts = $derived(repo.status.unstaged.filter((f) => f.status === 'conflicted').length);
  const text = $derived(describeOperation(op, conflicts));
  const continuable = $derived(['rebase', 'cherry-pick', 'revert', 'am'].includes(op.state));

  async function abort() {
    if (await confirmDanger(`${text.abort}? Changes made while resolving are thrown away and the branch goes back to where it was.`, text.abort))
      await repo.abortOperation();
  }
</script>

<div class="banner" role="status">
  <TriangleAlert size={15} />
  <div class="text">
    <strong>{text.title}</strong>
    <span>{text.detail}</span>
  </div>
  {#if conflicts && repo.view !== 'changes'}
    <button class="btn small" onclick={() => (repo.view = 'changes')}>Show Conflicts</button>
  {/if}
  {#if op.state === 'rebase'}
    <button class="btn small" disabled={repo.busy} onclick={() => repo.skipCommit()} title="Leave this commit out and go on">Skip Commit</button>
  {/if}
  {#if continuable}
    <button class="btn small primary" disabled={repo.busy || conflicts > 0} onclick={() => repo.continueOperation()}>Continue</button>
  {/if}
  {#if op.state !== 'bisect'}
    <button class="btn small" disabled={repo.busy} onclick={abort}>{text.abort}</button>
  {/if}
</div>

<style>
  .banner {
    flex: none;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 7px 12px;
    color: var(--fg);
    background: color-mix(in srgb, var(--status-conflict) 14%, var(--bg));
    border-bottom: 1px solid var(--border);
  }
  .banner > :global(svg) {
    flex: none;
    color: var(--status-conflict);
  }
  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    gap: 8px;
    align-items: baseline;
    overflow: hidden;
    white-space: nowrap;
  }
  .text span {
    color: var(--fg-muted);
    overflow: hidden;
    text-overflow: ellipsis;
  }
</style>
