<script lang="ts">
  // Renders the form queued by `form()` (see form.svelte.ts).
  import { formState, initialValues, problem, type FormValues } from './form.svelte';

  let dialog: HTMLDialogElement;
  let values = $state<FormValues>({});
  let error = $state<string | null>(null);

  const pending = $derived(formState.current);

  $effect(() => {
    if (pending) {
      values = initialValues(pending.spec.fields);
      error = null;
      if (!dialog.open) dialog.showModal();
      // Focus the first editable field.
      queueMicrotask(() => dialog.querySelector<HTMLElement>('input:not([type=checkbox]), textarea, select')?.focus());
    } else if (dialog.open) {
      dialog.close();
    }
  });

  function finish(result: FormValues | null) {
    const p = formState.current;
    formState.current = null;
    p?.resolve(result);
  }

  function submit(e: SubmitEvent) {
    e.preventDefault();
    if (!pending) return;
    error = problem(pending.spec, values);
    if (!error) finish($state.snapshot(values));
  }
</script>

<dialog bind:this={dialog} onclose={() => formState.current && finish(null)}>
  {#if pending}
    {@const spec = pending.spec}
    <form onsubmit={submit}>
      <h2>{spec.title}</h2>
      {#if spec.message}<p class="message">{spec.message}</p>{/if}
      {#each spec.fields as f (f.key)}
        {#if f.kind === 'checkbox'}
          <label class="check">
            <input type="checkbox" bind:checked={values[f.key] as boolean} />
            <span>{f.label}{#if f.hint}<span class="hint">{f.hint}</span>{/if}</span>
          </label>
        {:else if f.kind === 'info'}
          <div class="field"><span class="label">{f.label}</span><span class="info">{f.value}</span></div>
        {:else}
          <label class="field">
            <span class="label">{f.label}</span>
            {#if f.kind === 'text'}
              <input type="text" class:mono={f.mono} placeholder={f.placeholder} bind:value={values[f.key] as string} autocomplete="off" spellcheck="false" />
            {:else if f.kind === 'textarea'}
              <textarea rows="4" placeholder={f.placeholder} bind:value={values[f.key] as string}></textarea>
            {:else if f.kind === 'select'}
              <select bind:value={values[f.key] as string}>
                {#each f.options as o (o.value)}<option value={o.value}>{o.label}</option>{/each}
              </select>
            {/if}
          </label>
        {/if}
      {/each}
      {#if error}<p class="error">{error}</p>{/if}
      <div class="footer">
        <button type="button" class="btn" onclick={() => finish(null)}>Cancel</button>
        <button type="submit" class="btn primary" class:danger={spec.danger}>{spec.ok}</button>
      </div>
    </form>
  {/if}
</dialog>

<style>
  dialog {
    width: 440px;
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
    margin: 0 0 12px;
    font-size: 15px;
  }
  .message {
    margin: -4px 0 14px;
    color: var(--fg-muted);
    line-height: 1.45;
    white-space: pre-wrap;
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin-bottom: 12px;
  }
  .label {
    color: var(--fg-muted);
  }
  .info {
    font-family: var(--font-mono);
    font-size: 12px;
  }
  input[type='text'],
  textarea,
  select {
    width: 100%;
  }
  textarea {
    resize: vertical;
    font-family: inherit;
  }
  .mono {
    font-family: var(--font-mono);
  }
  .check {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    margin-bottom: 8px;
  }
  .check input {
    margin-top: 2px;
  }
  .hint {
    display: block;
    font-size: 12px;
    color: var(--fg-muted);
  }
  .error {
    margin: 4px 0 0;
    color: var(--danger);
    white-space: pre-wrap;
  }
  .footer {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 16px;
  }
  .btn.danger {
    background: var(--danger);
  }
</style>
