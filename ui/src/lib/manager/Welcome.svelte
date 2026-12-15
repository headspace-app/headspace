<script lang="ts">
  // Repository Manager content before any repository is selected.
  import { Download, FolderOpen } from '@lucide/svelte';
</script>

<div class="welcome">
  <img src="/icon.png" alt="" width="96" height="96" />
  <h1>Welcome to Headspace</h1>
  <p>Open a repository to start.</p>
  <div class="actions">
    <!-- Opening and cloning arrive in phase 1. -->
    <button class="btn" disabled title="Coming in the next build"><FolderOpen size={14} /> Open…</button>
    <button class="btn" disabled title="Coming in the next build"><Download size={14} /> Clone…</button>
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
