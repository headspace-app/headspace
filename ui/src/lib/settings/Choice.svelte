<script lang="ts" generics="T extends string">
  // A choice between a few values, side by side. Radio buttons underneath, so the arrow keys
  // move between them.
  interface Props {
    name: string;
    label: string;
    value: T;
    options: readonly { value: T; label: string }[];
    onchange: (value: T) => void;
  }
  let { name, label, value, options, onchange }: Props = $props();
</script>

<div class="choice" role="radiogroup" aria-label={label}>
  {#each options as o (o.value)}
    <label><input type="radio" {name} value={o.value} checked={value === o.value} onchange={() => onchange(o.value)} /><span>{o.label}</span></label>
  {/each}
</div>

<style>
  .choice {
    flex: none;
    display: flex;
    padding: 2px;
    background: var(--bg-field);
    border-radius: 7px;
  }
  label {
    position: relative;
  }
  input {
    position: absolute;
    inset: 0;
    opacity: 0;
  }
  span {
    display: block;
    padding: 0 12px;
    font-size: 12px;
    line-height: 22px;
    color: var(--fg-muted);
    border-radius: 5px;
  }
  label:hover span {
    color: var(--fg);
  }
  input:checked + span {
    font-weight: 500;
    color: var(--fg);
    background: var(--bg-segment);
    box-shadow: 0 1px 2px rgb(0 0 0 / 0.12);
  }
  input:focus-visible + span {
    outline: 2px solid var(--accent);
  }
</style>
