<script lang="ts">
  // A pull request's state as an icon in its color: open, draft, merged or closed.
  import { GitMerge, GitPullRequest, GitPullRequestClosed, GitPullRequestDraft } from '@lucide/svelte';
  import type { PullSummary } from '../ipc';

  let { pull, size = 15 }: { pull: Pick<PullSummary, 'state' | 'draft'>; size?: number } = $props();
  const look = $derived(
    pull.state === 'merged' ? { icon: GitMerge, color: 'var(--merged)', label: 'Merged' }
    : pull.state === 'closed' ? { icon: GitPullRequestClosed, color: 'var(--danger)', label: 'Closed' }
    : pull.draft ? { icon: GitPullRequestDraft, color: 'var(--fg-muted)', label: 'Draft' }
    : { icon: GitPullRequest, color: 'var(--success)', label: 'Open' },
  );
  const Icon = $derived(look.icon);
</script>

<span class="icon" style:color={look.color} title={look.label}><Icon {size} /></span>

<style>
  .icon {
    flex: none;
    display: inline-flex;
  }
</style>
