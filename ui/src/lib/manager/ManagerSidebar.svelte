<script lang="ts">
  // Repository Manager sidebar: Services, Recent, Repositories (filled in phase 1).
  import { ChevronDown, Cloud } from '@lucide/svelte';
</script>

<section>
  <h3><ChevronDown size={12} /> Services</h3>
  <div class="row"><Cloud size={14} strokeWidth={1.6} /> Accounts</div>
</section>
<section>
  <h3><ChevronDown size={12} /> Recent</h3>
  <div class="empty">No recent repositories</div>
</section>
<section>
  <h3><ChevronDown size={12} /> Repositories</h3>
  <div class="empty">No repositories added</div>
</section>

<style>
  section {
    margin-bottom: 8px;
  }
  h3 {
    display: flex;
    align-items: center;
    gap: 4px;
    margin: 0;
    height: var(--row-height);
    font-size: 13px;
    font-weight: 600;
    color: var(--fg-muted);
  }
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
    height: var(--row-height);
    padding-left: 20px;
    border-radius: 6px;
  }
  .row:hover {
    background: var(--bg-hover);
  }
  .empty {
    padding-left: 20px;
    font-size: 12px;
    color: var(--fg-faint);
  }
</style>
