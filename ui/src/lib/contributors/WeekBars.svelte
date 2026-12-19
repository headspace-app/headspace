<script lang="ts">
  // Commits per week as thin bars on a shared baseline (one series: one color, no legend).
  // Each week has a full-height hover target with the exact count.
  import { barHeights } from './activity';

  let { weeks, height = 40, label }: { weeks: number[]; height?: number; label: string } = $props();

  const heights = $derived(barHeights(weeks));
  const WEEK = 7 * 24 * 3600 * 1000;

  function tip(i: number): string {
    const end = new Date(Date.now() - (weeks.length - 1 - i) * WEEK);
    const start = new Date(end.getTime() - WEEK + 24 * 3600 * 1000);
    const f = (d: Date) => d.toLocaleDateString(undefined, { month: 'short', day: 'numeric' });
    const n = weeks[i];
    return `${f(start)} – ${f(end)}: ${n} ${n === 1 ? 'commit' : 'commits'}`;
  }
</script>

<svg class="bars" viewBox="0 0 {weeks.length * 6} {height}" preserveAspectRatio="none" role="img" aria-label={label} style:height="{height}px">
  {#each weeks as _, i (i)}
    <g>
      <title>{tip(i)}</title>
      <!-- Hit target: the whole column. -->
      <rect class="hit" x={i * 6} y="0" width="6" height={height} />
      {#if heights[i] > 0}
        <rect class="bar" x={i * 6 + 1} y={height - heights[i] * height} width="4" height={heights[i] * height} rx="1" />
      {/if}
    </g>
  {/each}
  <line class="base" x1="0" x2={weeks.length * 6} y1={height - 0.5} y2={height - 0.5} />
</svg>

<style>
  .bars {
    display: block;
    width: 100%;
  }
  .hit {
    fill: transparent;
  }
  g:hover .hit {
    fill: var(--bg-hover);
  }
  .bar {
    fill: var(--accent);
  }
  g:hover .bar {
    fill: var(--accent-strong, var(--accent));
    opacity: 0.85;
  }
  .base {
    stroke: var(--border);
    stroke-width: 1;
    vector-effect: non-scaling-stroke;
  }
</style>
