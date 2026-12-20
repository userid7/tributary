<script>
  import Button from '../ui/Button.svelte'
  import Loading from '../ui/Loading.svelte'
  import ErrorState from '../ui/ErrorState.svelte'
  import { dateRange, shortDay, daysLeft } from '../app/board.js'
  import { burndown as t } from '../app/strings/sprintReport.js'

  // The burndown chart of the sprint report (DESIGN 5.25): remaining work as a stepped `--action` line,
  // the ideal line dashed, today as a thin vertical line, both lines named at their right ends. `data` is
  // GET .../sprints/{id}/burndown ({ unit, days, ideal, total }); `totals` the sprint's totals (for the
  // words); `today` is a YYYY-MM-DD. `status` is ready, loading, error, notstarted or nodates. The chart is
  // an image with a summary for a name; "Show as table" swaps in the same numbers as a table, and a hidden
  // table with them is always there for screen readers.
  let { sprint, data = null, totals = null, status = 'ready', today = new Date().toISOString().slice(0, 10), onretry = undefined } = $props()

  const W_MIN = 320
  const M = { l: 40, r: 56, t: 12, b: 28 }
  const H = 240 // keep equal to --chart-h (DESIGN 9)
  let width = $state(640)
  let box = $state(null)
  // The chart is drawn at its box's width; a window resize measures again (no ResizeObserver binding: its runtime would sit in the shared first load).
  $effect(() => {
    if (!box) return
    const measure = () => (width = box.clientWidth || 640)
    measure()
    window.addEventListener('resize', measure)
    return () => window.removeEventListener('resize', measure)
  })
  let asTable = $state(false)

  let points = $derived(data?.unit === 'points')
  let dates = $derived(data ? data.ideal.map((d) => d.date) : [])
  let n = $derived(dates.length)
  let w = $derived(Math.max(W_MIN, width))
  let top = $derived(Math.max(data?.total ?? 0, ...(data?.days ?? []).map((d) => d.remaining), 1))
  let step = $derived(top <= 10 ? 5 : top <= 50 ? 10 : top <= 100 ? 25 : 50)
  let max = $derived(Math.ceil(top / step) * step)
  const x = (i) => M.l + (n < 2 ? 0 : (i * (w - M.l - M.r)) / (n - 1))
  const y = (v) => M.t + (H - M.t - M.b) * (1 - v / max)
  const fmt = (v) => String(Math.round(v * 10) / 10)

  let actual = $derived.by(() => {
    const d = data?.days ?? []
    return d.map((p, i) => `${i ? `H${x(i)} V` : 'M'}${i ? '' : `${x(0)} `}${y(p.remaining)}`).join(' ')
  })
  let idealPath = $derived(data ? data.ideal.map((p, i) => `${i ? 'L' : 'M'}${x(i)} ${y(p.remaining)}`).join(' ') : '')
  let lastActual = $derived(data?.days.length ? data.days.at(-1).remaining : null)
  let idealEnd = $derived(data ? y(data.ideal.at(-1)?.remaining ?? 0) : 0)
  let leftY = $derived(lastActual === null ? 0 : Math.abs(y(lastActual) - idealEnd) < 14 ? y(lastActual) - 7 : y(lastActual))
  let idealY = $derived(lastActual !== null && Math.abs(y(lastActual) - idealEnd) < 14 ? idealEnd + 9 : idealEnd)
  let todayIdx = $derived(dates.indexOf(today))
  let ticks = $derived([0, 1, 2, 3].map((k) => (max * k) / 3))
  let labelEvery = $derived(Math.max(1, Math.ceil(n / Math.max(2, Math.floor((w - M.l - M.r) / 64)))))
  let range = $derived(dateRange(sprint.starts_on, sprint.ends_on))
  let title = $derived((points ? t.titlePoints : t.titleCount)(sprint.name, range))

  let summary = $derived.by(() => {
    if (!data || !totals || lastActual === null) return title
    const all = points ? totals.points : totals.tickets
    const left = fmt(lastActual)
    const done = fmt(Math.max(0, all - lastActual))
    const days = sprint.state === 'active' && sprint.ends_on && daysLeft(sprint.ends_on) > 0 ? t.toGo(daysLeft(sprint.ends_on)) : ''
    return (points ? t.summaryPoints : t.summaryCount)(done, fmt(all), left, days)
  })
</script>

<section class="burn" aria-label={title}>
  {#if status === 'loading'}
    <Loading variant="rows" label={t.loading} />
  {:else if status === 'error'}
    <ErrorState title={t.errorTitle} cause={t.error} action={onretry ? { label: t.retry, onclick: onretry } : undefined} />
  {:else if status === 'notstarted'}
    <p class="empty">{t.notStarted(sprint.name)}</p>
  {:else if status === 'nodates'}
    <p class="empty">{t.noDates(sprint.name)}</p>
  {:else if data}
    <div class="top">
      <h2 class="title">{title}</h2>
      <Button variant="ghost" size="mini" onclick={() => (asTable = !asTable)}>{asTable ? t.showChart : t.showTable}</Button>
    </div>
    {#if !points}<p class="note">{t.noPoints}</p>{/if}
    {#snippet table(visible)}
      <table class:data={visible} class:sr={!visible} aria-label={t.tableLabel}>
        <thead>
          <tr><th scope="col">{t.day}</th><th scope="col">{points ? t.leftPoints : t.leftTickets}</th><th scope="col">{t.idealCol}</th></tr>
        </thead>
        <tbody>
          {#each data.ideal as p, i (p.date)}
            <tr>
              <th scope="row">{shortDay(p.date)}</th>
              <td>{data.days[i] ? fmt(data.days[i].remaining) : ''}</td>
              <td>{fmt(p.remaining)}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/snippet}
    {#if asTable}
      {@render table(true)}
    {:else}
      <div class="chart" bind:this={box}>
        <svg {width} height={H} viewBox={`0 0 ${w} ${H}`} role="img" aria-label={summary}>
          {#each ticks as v (v)}
            <line class="axis" x1={M.l} x2={w - M.r} y1={y(v)} y2={y(v)} />
            <text class="tick" x={M.l - 6} y={y(v) + 4} text-anchor="end">{fmt(v)}</text>
          {/each}
          {#each dates as d, i (d)}
            {#if i % labelEvery === 0 || i === n - 1}<text class="tick" x={x(i)} y={H - 8} text-anchor={i === 0 ? 'start' : i === n - 1 ? 'end' : 'middle'}>{shortDay(d)}</text>{/if}
          {/each}
          {#if todayIdx >= 0}
            <line class="today" x1={x(todayIdx)} x2={x(todayIdx)} y1={M.t} y2={H - M.b} />
            <text class="tick" x={x(todayIdx) + 4} y={M.t + 10}>{t.today}</text>
          {/if}
          <path class="ideal" d={idealPath} />
          <path class="actual" d={actual} />
          {#if lastActual !== null}
            <text class="end" x={w - M.r + 6} y={leftY + 4}>{t.left}</text>
            <text class="end ideal-label" x={w - M.r + 6} y={idealY + 4}>{t.ideal}</text>
          {/if}
        </svg>
      </div>
      {@render table(false)}
    {/if}
  {/if}
</section>

<style>
  .burn {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
    padding: var(--s-4);
    border: 1px solid var(--line);
    border-radius: var(--r-3);
    background: var(--surface);
  }

  .top {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-2);
  }

  .title {
    margin: 0;
    font-size: var(--t-h3);
    line-height: var(--t-h3-lh);
    font-weight: 600;
  }

  .note,
  .empty {
    margin: 0;
    color: var(--ink-muted);
    font-size: var(--t-ui);
  }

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

  .today {
    stroke: var(--line-strong);
    stroke-width: 1;
  }

  .actual {
    fill: none;
    stroke: var(--action);
    stroke-width: 2;
    stroke-linejoin: miter;
  }

  .ideal {
    fill: none;
    stroke: var(--ink-muted);
    stroke-width: 1;
    stroke-dasharray: 4 3;
  }

  .tick,
  .end {
    fill: var(--ink-muted);
    font-family: var(--font-sans);
    font-size: var(--t-small);
  }

  .end {
    fill: var(--ink);
    font-weight: 600;
  }

  .end.ideal-label {
    fill: var(--ink-muted);
    font-weight: 400;
  }

  .data {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--t-ui);
  }

  .data th,
  .data td {
    padding: var(--s-1) var(--s-3);
    border-top: 1px solid var(--line);
    text-align: left;
    font-weight: 400;
  }

  .data thead th {
    border-top: 0;
    background: var(--sunken);
    color: var(--ink-muted);
    font-size: var(--t-small);
    font-weight: 600;
  }

  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    margin: -1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
</style>
