<script lang="ts">
  // Small colored square before a file name: modified, added, deleted, renamed…
  import type { FileStatus } from '../ipc';

  let { status }: { status: FileStatus } = $props();

  const look: Record<FileStatus, { glyph: string; color: string; label: string }> = {
    modified: { glyph: '•••', color: 'var(--status-modified)', label: 'Modified' },
    added: { glyph: '+', color: 'var(--status-added)', label: 'Added' },
    deleted: { glyph: '−', color: 'var(--status-deleted)', label: 'Deleted' },
    renamed: { glyph: '→', color: 'var(--status-renamed)', label: 'Renamed' },
    copied: { glyph: '⧉', color: 'var(--status-renamed)', label: 'Copied' },
    typeChanged: { glyph: 'T', color: 'var(--status-modified)', label: 'Type changed' },
    untracked: { glyph: '?', color: 'var(--status-untracked)', label: 'Untracked' },
    conflicted: { glyph: '!', color: 'var(--status-conflict)', label: 'Conflict' },
  };
</script>

<span class="badge" style:background={look[status].color} title={look[status].label} role="img" aria-label={look[status].label}>{look[status].glyph}</span>

<style>
  .badge {
    flex: none;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 16px;
    height: 14px;
    border-radius: 3px;
    color: #fff;
    font-size: 9px;
    font-weight: 700;
    letter-spacing: -0.5px;
    line-height: 1;
  }
</style>
