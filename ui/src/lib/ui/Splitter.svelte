<script lang="ts">
  // Drag handle between two panes. `axis="x"` resizes a width (handle is vertical);
  // `axis="y"` a height. `invert` when the sized pane is after the handle.
  interface Props {
    axis: 'x' | 'y';
    size: number;
    min: number;
    max: number;
    invert?: boolean;
    onchange: (size: number) => void;
  }
  let { axis, size, min, max, invert = false, onchange }: Props = $props();

  let start: { pos: number; size: number } | null = null;

  function down(e: PointerEvent) {
    e.preventDefault();
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    start = { pos: axis === 'x' ? e.clientX : e.clientY, size };
  }
  function move(e: PointerEvent) {
    if (!start) return;
    const delta = (axis === 'x' ? e.clientX : e.clientY) - start.pos;
    onchange(Math.round(Math.min(max, Math.max(min, start.size + (invert ? -delta : delta)))));
  }
  const up = () => (start = null);
</script>

<div
  class="splitter {axis}"
  role="separator"
  aria-orientation={axis === 'x' ? 'vertical' : 'horizontal'}
  onpointerdown={down}
  onpointermove={move}
  onpointerup={up}
  onpointercancel={up}
></div>

<style>
  .splitter {
    flex: none;
    position: relative;
    z-index: 2;
    background: var(--border);
  }
  /* A wider invisible grab area around the one-pixel line. */
  .splitter::after {
    content: '';
    position: absolute;
  }
  .x {
    width: 1px;
    cursor: col-resize;
  }
  .x::after {
    inset: 0 -4px;
  }
  .y {
    height: 1px;
    cursor: row-resize;
  }
  .y::after {
    inset: -4px 0;
  }
</style>
