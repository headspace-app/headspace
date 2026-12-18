<script lang="ts">
  // Questions from git or ssh during fetch, pull or push (username, password, passphrase,
  // host key confirmation). Answers go straight back to git and are not kept here; git's
  // credential helper (the macOS keychain) remembers them if it is set up to.
  import { listen } from '@tauri-apps/api/event';
  import { onMount } from 'svelte';
  import * as ipc from '../ipc';
  import type { AskpassPrompt } from '../ipc';

  let dialog: HTMLDialogElement;
  let queue = $state<AskpassPrompt[]>([]);
  let answer = $state('');
  const current = $derived(queue[0] ?? null);

  onMount(() => {
    const un = listen<AskpassPrompt>('askpass', (e) => {
      queue.push(e.payload);
    });
    return () => void un.then((f) => f());
  });

  $effect(() => {
    if (current) {
      answer = '';
      if (!dialog.open) dialog.showModal();
      queueMicrotask(() => dialog.querySelector('input')?.focus());
    } else if (dialog.open) {
      dialog.close();
    }
  });

  function reply(value: string | null) {
    const p = queue.shift();
    if (p) void ipc.askpassAnswer(p.request, value);
  }

  /** "Password for 'https://me@github.com': " → title and the host it is for. */
  const title = $derived.by(() => {
    const p = current?.prompt.toLowerCase() ?? '';
    if (p.includes('passphrase')) return 'SSH Key Passphrase';
    if (p.includes('yes/no')) return 'Unknown Host';
    if (p.includes('username')) return 'Username';
    if (current?.secret) return 'Password';
    return 'Git Needs Input';
  });
</script>

<dialog bind:this={dialog} oncancel={(e) => (e.preventDefault(), reply(null))}>
  {#if current}
    <form
      onsubmit={(e) => {
        e.preventDefault();
        reply(answer);
      }}
    >
      <h2>{title}</h2>
      <p class="prompt">{current.prompt}</p>
      <input
        type={current.secret ? 'password' : 'text'}
        bind:value={answer}
        autocomplete="off"
        spellcheck="false"
        aria-label={current.prompt}
      />
      {#if current.secret}<p class="hint">Sent only to git. Your credential helper may remember it.</p>{/if}
      <div class="footer">
        <button type="button" class="btn" onclick={() => reply(null)}>Cancel</button>
        <button type="submit" class="btn primary">OK</button>
      </div>
    </form>
  {/if}
</dialog>

<style>
  dialog {
    width: 420px;
    padding: 20px;
    color: var(--fg);
    background: var(--bg-elevated);
    border: 1px solid var(--border);
    border-radius: 10px;
    box-shadow: 0 12px 40px rgba(0, 0, 0, 0.25);
  }
  dialog::backdrop {
    background: rgba(0, 0, 0, 0.2);
  }
  h2 {
    margin: 0 0 8px;
    font-size: 15px;
  }
  .prompt {
    margin: 0 0 12px;
    color: var(--fg-muted);
    word-break: break-word;
    white-space: pre-wrap;
  }
  input {
    width: 100%;
  }
  .hint {
    margin: 6px 0 0;
    font-size: 12px;
    color: var(--fg-muted);
  }
  .footer {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 16px;
  }
</style>
