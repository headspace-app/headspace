<script lang="ts">
  // A review comment thread on a diff line: its comments, and a box to answer (or, for a
  // new thread, the first comment).
  import { relativeTime } from '../format';
  import type { ReviewComment } from '../ipc';
  import CommentBody from './CommentBody.svelte';

  interface Props {
    comments: ReviewComment[];
    /** Bases for relative links and `#123` (see CommentBody). */
    files: string;
    issues: string;
    /** "Open on GitLab" */
    site: string;
    /** A new thread: the box is open and Cancel closes it. */
    fresh?: boolean;
    onsend: (body: string) => Promise<boolean>;
    oncancel?: () => void;
    onopen?: (url: string) => void;
  }
  let { comments, files, issues, site, fresh = false, onsend, oncancel, onopen }: Props = $props();

  // svelte-ignore state_referenced_locally
  let writing = $state(fresh);
  let text = $state('');
  let sending = $state(false);

  async function send() {
    if (!text.trim() || sending) return;
    sending = true;
    const ok = await onsend(text.trim());
    sending = false;
    if (ok) {
      text = '';
      writing = false;
    }
  }

  function keydown(e: KeyboardEvent) {
    if (e.key === 'Enter' && (e.metaKey || e.ctrlKey)) {
      e.preventDefault();
      void send();
    } else if (e.key === 'Escape') {
      e.preventDefault();
      writing = false;
      oncancel?.();
    }
  }
</script>

<div class="thread">
  {#each comments as c (c.id)}
    <div class="comment">
      <div class="who">
        <b>{c.author}</b>
        <button class="time" title="Open on {site}" onclick={() => onopen?.(c.url)}>{relativeTime(c.time)}</button>
      </div>
      <CommentBody text={c.body} {files} {issues} />
    </div>
  {/each}
  {#if writing}
    <!-- svelte-ignore a11y_autofocus -->
    <textarea rows="3" bind:value={text} onkeydown={keydown} placeholder={comments.length ? 'Reply…' : 'Comment on this line…'} autofocus></textarea>
    <div class="buttons">
      <button
        class="btn small"
        onclick={() => {
          writing = false;
          text = '';
          oncancel?.();
        }}>Cancel</button
      >
      <button class="btn small primary" disabled={!text.trim() || sending} onclick={send}>{sending ? 'Sending…' : comments.length ? 'Reply' : 'Comment'}</button>
    </div>
  {:else}
    <button class="reply" onclick={() => (writing = true)}>Reply…</button>
  {/if}
</div>

<style>
  .thread {
    margin: 4px 12px 8px calc(var(--digits, 3) * 2ch + 40px);
    max-width: 760px;
    padding: 8px 12px;
    font: 13px/1.45 var(--font-ui);
    white-space: normal;
    background: var(--bg-elevated);
    border: 1px solid var(--border);
    border-radius: 8px;
  }
  .comment + .comment {
    margin-top: 8px;
    padding-top: 8px;
    border-top: 1px solid var(--border);
  }
  .who {
    display: flex;
    gap: 8px;
    align-items: baseline;
    margin-bottom: 2px;
  }
  .time {
    padding: 0;
    font: inherit;
    font-size: 12px;
    color: var(--fg-muted);
    background: none;
    border: none;
  }
  .time:hover {
    text-decoration: underline;
  }
  textarea {
    display: block;
    width: 100%;
    margin-top: 8px;
    box-sizing: border-box;
    font: inherit;
    resize: vertical;
  }
  .buttons {
    display: flex;
    justify-content: flex-end;
    gap: 6px;
    margin-top: 6px;
  }
  .reply {
    margin-top: 6px;
    padding: 0;
    font: inherit;
    font-size: 12px;
    color: var(--accent);
    background: none;
    border: none;
  }
</style>
