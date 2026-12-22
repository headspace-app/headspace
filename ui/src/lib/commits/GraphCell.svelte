<script lang="ts" module>
  /** Width of one graph lane in pixels. */
  export const LANE = 14;
</script>

<script lang="ts">
  // One row of the commit graph: lines in and out of the row and the commit's dot.
  import type { GraphRow } from '../ipc';

  let { graph, height, merge, current }: { graph: GraphRow; height: number; merge: boolean; current: boolean } =
    $props();

  const x = (lane: number) => lane * LANE + LANE / 2;
  const color = (c: number) => `var(--lane-${c})`;
  const mid = $derived(height / 2);

  function path(x1: number, y1: number, x2: number, y2: number): string {
    if (x1 === x2) return `M${x1} ${y1}L${x2} ${y2}`;
    const m = (y1 + y2) / 2;
    return `M${x1} ${y1}C${x1} ${m} ${x2} ${m} ${x2} ${y2}`;
  }

  /** One path per color, however many lines: wide graphs stay a few elements a row. */
  const byColor = $derived.by(() => {
    const out = new Map<number, string>();
    for (const e of graph.edges) {
      const d =
        e.kind === 'pass'
          ? path(x(e.from), 0, x(e.to), height)
          : e.kind === 'in'
            ? path(x(e.from), 0, x(graph.lane), mid)
            : path(x(graph.lane), mid, x(e.to), height);
      out.set(e.color, (out.get(e.color) ?? '') + d);
    }
    return [...out];
  });
</script>

<svg width={graph.width * LANE} {height} aria-hidden="true">
  {#each byColor as [c, d] (c)}
    <path {d} stroke={color(c)} />
  {/each}
  <circle
    cx={x(graph.lane)}
    cy={mid}
    r={current ? 5.5 : 4.5}
    fill={merge ? 'var(--bg)' : color(graph.color)}
    stroke={color(graph.color)}
    stroke-width={merge ? 2.5 : current ? 2 : 0}
  />
</svg>

<style>
  svg {
    display: block;
    overflow: visible;
  }
  path {
    fill: none;
    stroke-width: 2;
  }
</style>
