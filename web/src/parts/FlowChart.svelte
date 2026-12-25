<script>
  import ReportCard from './ReportCard.svelte'
  import ChoiceGroup from '../ui/ChoiceGroup.svelte'
  import DataTable from '../ui/DataTable.svelte'
  import { fmt, scale, fitWidth } from '../app/chart.js'
  import { shortDay } from '../app/board.js'
  import { flow as t } from '../app/strings/reports.js'

  // Cumulative flow (SPEC 17.9, DESIGN 5.25): live tickets per status category for each day, stacked
  // (done at the bottom, to do on top). `data` is GET .../reports/flow ({ days: [{ date, todo, in_progress,
  // done }] }); `range` is the number of days shown (14, 30 or 90) and `onrange` is called with a new one.
  // `busy` keeps the old chart while new numbers load; `status` is ready, loading or error.
  let { data = null, status = 'ready', range = 30, onrange = undefined, busy = false, onretry = undefined } = $props()

  const M = { l: 40, r: 12, t: 12, b: 28 }
  const H = 240 // keep equal to --chart-h (DESIGN 9)
  const W_MIN = 320
  let width = $state(640)
  let box = $state(null)
  $effect(() => (box ? fitWidth(box, (v) => (width = v)) : undefined))

  const BANDS = [
    { key: 'done', label: t.done, tone: 'high' },
    { key: 'in_progress', label: t.inProgress, tone: 'mid' },
    { key: 'todo', label: t.todo, tone: 'low' },
  ]
  const OPTIONS = [14, 30, 90].map((value) => ({ value, label: t.days(value) }))

  let list = $derived(data?.days ?? [])
  let n = $derived(list.length)
  let empty = $derived(list.every((d) => d.todo + d.in_progress + d.done === 0))
  let shown = $derived(status === 'ready' && empty ? 'empty' : status)
  let w = $derived(Math.max(W_MIN, width))
  let axis = $derived(scale(Math.max(1, ...list.map((d) => d.todo + d.in_progress + d.done))))
  const x = (i) => M.l + (n < 2 ? 0 : (i * (w - M.l - M.r)) / (n - 1))
  const y = (v) => M.t + (H - M.t - M.b) * (1 - v / axis.max)
  let labelEvery = $derived(Math.max(1, Math.ceil(n / Math.max(2, Math.floor((w - M.l - M.r) / 64)))))

  // Each band is the area between the running total below it and the one including it.
  let areas = $derived(
    BANDS.map((band, b) => {
      const low = list.map((d) => BANDS.slice(0, b).reduce((sum, k) => sum + d[k.key], 0))
      const top = list.map((d, i) => low[i] + d[band.key])
      const edge = (v) => v.map((e, i) => `${x(i)} ${y(e)}`)
      return { ...band, d: n ? `M${edge(top).join('L')}L${edge(low).reverse().join('L')}Z` : '' }
    }),
  )

  let summary = $derived.by(() => {
    if (!n) return ''
    const last = list.at(-1)
    return t.summary(last.todo, last.in_progress, last.done, last.done - list[0].done, n)
  })
  const columns = [
    { key: 'day', label: t.day },
    { key: 'todo', label: t.todo },
    { key: 'in_progress', label: t.inProgress },
    { key: 'done', label: t.done },
  ]
  let rows = $derived(list.map((d) => ({ ...d, day: shortDay(d.date) })).reverse())
  const legend = [...BANDS].reverse().map(({ label, tone }) => ({ label, tone }))
</script>

<ReportCard
  title={t.title}
  {summary}
  status={shown}
  loading={t.loading}
  error={{ title: t.errorTitle }}
  {onretry}
  empty={{ title: t.emptyTitle, cause: t.empty }}
  {legend}
  {busy}
>
  {#snippet controls()}
    <ChoiceGroup label={t.range} options={OPTIONS} value={range} onchange={onrange} />
  {/snippet}
  <div class="chart" bind:this={box}>
    <svg width={w} height={H} viewBox={`0 0 ${w} ${H}`} role="img" aria-label={`${t.chart(n)}. ${summary}`}>
      {#each axis.ticks as v (v)}
        <line class="axis" x1={M.l} x2={w - M.r} y1={y(v)} y2={y(v)} />
        <text class="tick" x={M.l - 6} y={y(v) + 4} text-anchor="end">{fmt(v)}</text>
      {/each}
      {#each areas as a (a.key)}
        <path class={`area ${a.tone}`} d={a.d} />
      {/each}
      {#each list as d, i (d.date)}
        {#if (n - 1 - i) % labelEvery === 0}<text class="tick" x={x(i)} y={H - 8} text-anchor={i === 0 ? 'start' : i === n - 1 ? 'end' : 'middle'}>{shortDay(d.date)}</text>{/if}
      {/each}
    </svg>
  </div>
  {#snippet table()}
    <DataTable {columns} {rows} rowKey="date" label={t.chart(n)} />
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

  .area {
    stroke: var(--surface);
    stroke-width: 2;
    stroke-linejoin: round;
  }

  .area.low {
    fill: var(--chart-todo);
  }

  .area.mid {
    fill: var(--chart-progress);
  }

  .area.high {
    fill: var(--chart-done);
  }
</style>
