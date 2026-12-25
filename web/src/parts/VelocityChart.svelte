<script>
  import ReportCard from './ReportCard.svelte'
  import DataTable from '../ui/DataTable.svelte'
  import { fmt, scale, barPath, fitWidth, clip } from '../app/chart.js'
  import { velocity as t } from '../app/strings/reports.js'

  // Velocity (SPEC 17.9, DESIGN 5.25): two bars per closed sprint, committed and completed, oldest first.
  // `data` is GET .../reports/velocity ({ unit, sprints: [{ id, name, committed, completed, ... }] });
  // `status` is ready, loading or error; `backlogHref` is where the empty state points. The summary sentence names the chart; the numbers are in the
  // table under "Show the numbers" and every bar has a tooltip.
  let { data = null, status = 'ready', onretry = undefined, backlogHref = '#' } = $props()

  const M = { l: 40, r: 12, t: 12, b: 32 }
  const H = 240 // keep equal to --chart-h (DESIGN 9)
  const GROUP = 64 // the narrowest a sprint's pair of bars and name may be
  let width = $state(640)
  let box = $state(null)
  $effect(() => (box ? fitWidth(box, (v) => (width = v)) : undefined))

  let list = $derived(data?.sprints ?? [])
  let unit = $derived(data?.unit === 'points' ? 'points' : 'tickets')
  let shown = $derived(status === 'ready' && list.length === 0 ? 'empty' : status)
  let n = $derived(list.length)
  let w = $derived(Math.max(width, M.l + M.r + n * GROUP))
  let axis = $derived(scale(Math.max(1, ...list.flatMap((s) => [s.committed, s.completed]))))
  const y = (v) => M.t + (H - M.t - M.b) * (1 - v / axis.max)
  let base = $derived(y(0))
  let slot = $derived((w - M.l - M.r) / Math.max(n, 1))
  let bar = $derived(Math.min(18, (slot - 16) / 2))

  let summary = $derived.by(() => {
    if (!n) return ''
    if (n === 1) return t.one(list[0].name, fmt(list[0].completed), fmt(list[0].committed), unit)
    const done = list.map((s) => s.completed)
    const avg = fmt(done.reduce((a, b) => a + b, 0) / n)
    // One number when every sprint did the same: "between 0 and 0" reads like a bug.
    if (Math.min(...done) === Math.max(...done)) return t.manySame(n, avg, unit)
    return t.many(n, avg, fmt(Math.min(...done)), fmt(Math.max(...done)), unit)
  })
  const bars = (s, i) => {
    const mid = M.l + slot * (i + 0.5)
    return [
      { key: 'low', what: t.committed, v: s.committed, x: mid - bar - 1 },
      { key: 'high', what: t.completed, v: s.completed, x: mid + 1 },
    ]
  }
  const columns = $derived([
    { key: 'name', label: t.sprint },
    { key: 'committed', label: t.committed },
    { key: 'completed', label: t.completed },
  ])
  const legend = [
    { label: t.committed, tone: 'low' },
    { label: t.completed, tone: 'high' },
  ]
</script>

<ReportCard
  title={t.title}
  {summary}
  note={data?.unit === 'count' ? t.noPoints : ''}
  status={shown}
  loading={t.loading}
  error={{ title: t.errorTitle }}
  {onretry}
  empty={{ title: t.emptyTitle, cause: t.empty, action: { label: t.openBacklog, href: backlogHref } }}
  {legend}
>
  <div class="chart" bind:this={box}>
    <svg width={w} height={H} viewBox={`0 0 ${w} ${H}`} role="img" aria-label={`${t.chart(unit)}. ${summary}`}>
      {#each axis.ticks as v (v)}
        <line class="axis" x1={M.l} x2={w - M.r} y1={y(v)} y2={y(v)} />
        <text class="tick" x={M.l - 6} y={y(v) + 4} text-anchor="end">{fmt(v)}</text>
      {/each}
      {#each list as s, i (s.id)}
        {#each bars(s, i) as b (b.key)}
          {#if b.v > 0}<path class={`bar ${b.key}`} d={barPath(b.x, y(b.v), bar, base)}><title>{t.tip(s.name, b.what.toLowerCase(), fmt(b.v), unit)}</title></path>{/if}
        {/each}
        <text class="tick" x={M.l + slot * (i + 0.5)} y={H - 10} text-anchor="middle"><title>{s.name}</title>{clip(s.name, slot - 8)}</text>
      {/each}
    </svg>
  </div>
  {#snippet table()}
    <DataTable {columns} rows={list} rowKey="id" label={t.chart(unit)} />
  {/snippet}
</ReportCard>

<style>
  .chart {
    width: 100%;
    min-height: var(--chart-h);
    overflow-x: auto;
  }

  svg {
    display: block;
    max-width: none;
  }

  .axis {
    stroke: var(--line);
    stroke-width: 1;
  }

  .tick {
    fill: var(--ink-muted);
    font-family: var(--font-sans);
    font-size: var(--t-small);
  }

  .bar.low {
    fill: var(--chart-todo);
  }

  .bar.high {
    fill: var(--chart-done);
  }
</style>
