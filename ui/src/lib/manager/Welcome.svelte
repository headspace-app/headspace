<script lang="ts">
  // Repository Manager content when no repository is selected: open, clone or create one.
  import { Download, FolderOpen, FolderPlus } from '@lucide/svelte';
  import { chooseAndOpen, newRepository } from './actions';

  let { onclone }: { onclone: () => void } = $props();
</script>

<div class="welcome">
  <img src="/icon.png" alt="" width="96" height="96" />
  <h1>Welcome to Headspace</h1>
  <p>Open a repository to start.</p>
  <div class="actions">
    <button class="btn" onclick={() => void chooseAndOpen()}><FolderOpen size={14} /> Open…</button>
    <button class="btn" onclick={onclone}><Download size={14} /> Clone…</button>
    <button class="btn" onclick={() => void newRepository()}><FolderPlus size={14} /> New…</button>
  </div>
</div>

<style>
  .welcome {
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 6px;
  }
  h1 {
    margin: 12px 0 0;
    font-size: 22px;
    font-weight: 600;
  }
  p {
    margin: 0 0 12px;
    color: var(--fg-muted);
  }
  .actions {
    display: flex;
    gap: 8px;
  }
</style>
