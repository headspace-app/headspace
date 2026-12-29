<script lang="ts">
  // An on/off setting. A checkbox underneath, so the keyboard and screen readers work as usual.
  let { id, checked, onchange }: { id: string; checked: boolean; onchange: (on: boolean) => void } = $props();
</script>

<input {id} type="checkbox" role="switch" aria-describedby="{id}-hint" {checked} onchange={(e) => onchange(e.currentTarget.checked)} />

<style>
  input {
    appearance: none;
    -webkit-appearance: none;
    flex: none;
    position: relative;
    width: 34px;
    height: 20px;
    margin: 0;
    background: var(--border-strong);
    border-radius: 10px;
    transition: background 0.15s;
  }
  input::after {
    content: '';
    position: absolute;
    top: 2px;
    left: 2px;
    width: 16px;
    height: 16px;
    background: #fff;
    border-radius: 50%;
    box-shadow: 0 1px 2px rgb(0 0 0 / 0.25);
    transition: transform 0.15s;
  }
  input:checked {
    background: var(--accent);
  }
  input:checked::after {
    transform: translateX(14px);
  }
  input:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  @media (prefers-reduced-motion: reduce) {
    input,
    input::after {
      transition: none;
    }
  }
</style>
