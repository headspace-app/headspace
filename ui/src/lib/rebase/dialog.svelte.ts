// The interactive rebase dialog's state: opened with the plan for a repository, rendered
// by RebaseDialog.svelte (mounted once in App).
import type { RebasePlan } from '../ipc';
import type { RepoTab } from '../repo/repo.svelte';

class RebaseDialogState {
  current = $state<{ repo: RepoTab; plan: RebasePlan } | null>(null);
}

export const rebaseDialog = new RebaseDialogState();
