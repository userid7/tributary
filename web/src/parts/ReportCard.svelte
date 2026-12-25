<script>
  import EmptyState from '../ui/EmptyState.svelte'
  import ErrorState from '../ui/ErrorState.svelte'
  import Loading from '../ui/Loading.svelte'
  import { reports as t } from '../app/strings/reports.js'

  // One report of the Reports tab (DESIGN 5.25): the question as the heading, one sentence that answers it,
  // the chart (`children`), a legend and the same numbers in a table under "Show the numbers" (`table`).
  // `status` is ready, loading, error or empty; `empty` is { title, cause, action }, `error` { title }.
  // `legend` is [{ label, tone }] with tone low, mid or high (the chart tokens). `busy` keeps the old chart in
  // place while new numbers load. `controls` sits between the summary and the chart.
  let { title, summary = '', note = '', status = 'ready', loading = '', error = {}, onretry = undefined, empty = {}, legend = [], busy = false, controls = undefined, children = undefined, table = undefined } = $props()

  const uid = $props.id()
</script>

<section class="card" aria-labelledby={`${uid}-q`} aria-busy={busy}>
  <h2 class="q" id={`${uid}-q`}>{title}</h2>
  {#if status === 'loading'}
    <Loading variant="rows" label={loading} />
  {:else if status === 'error'}
    <ErrorState title={error.title} cause={t.error} action={onretry ? { label: t.retry, onclick: onretry } : undefined} />
  {:else if status === 'empty'}
    <EmptyState title={empty.title} cause={empty.cause} action={empty.action} />
  {:else}
    <p class="summary">{summary}{#if busy} <span class="busy" role="status">{t.busy}</span>{/if}</p>
    {#if note}<p class="note">{note}</p>{/if}
    {@render controls?.()}
    {@render children?.()}
    {#if legend.length}
      <ul class="legend" aria-label={t.legendLabel}>
        {#each legend as item (item.label)}
          <li><span class={`swatch ${item.tone}`} aria-hidden="true"></span>{item.label}</li>
        {/each}
      </ul>
    {/if}
    {#if table}
      <details class="more">
        <summary>{t.showNumbers}</summary>
        <div class="table">{@render table()}</div>
      </details>
    {/if}
  {/if}
</section>

<style>
  .card {
    display: flex;
    flex-direction: column;
    gap: var(--group-gap);
    padding: var(--panel-pad);
    border: 1px solid var(--line);
    border-radius: var(--r-3);
    background: var(--surface);
  }

  .q {
    margin: 0;
    font-size: var(--t-h3);
    line-height: var(--t-h3-lh);
    font-weight: 600;
  }

  .summary,
  .note {
    margin: 0;
    color: var(--ink-muted);
    font-size: var(--t-ui);
  }

  .legend {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-2) var(--s-4);
    margin: 0;
    padding: 0;
    list-style: none;
    font-size: var(--t-small);
    color: var(--ink);
  }

  .legend li {
    display: flex;
    align-items: center;
    gap: var(--s-2);
  }

  .swatch {
    width: var(--s-3);
    height: var(--s-3);
    border-radius: var(--r-1);
  }

  .swatch.low {
    background: var(--chart-todo);
  }

  .swatch.mid {
    background: var(--chart-progress);
  }

  .swatch.high {
    background: var(--chart-done);
  }

  .more summary {
    min-height: var(--btn-h);
    display: flex;
    align-items: center;
    cursor: pointer;
    font-size: var(--t-ui);
    font-weight: 600;
  }

  .more summary:focus-visible {
    outline: 2px solid var(--action);
    outline-offset: 2px;
  }

  .table {
    padding-top: var(--s-2);
  }

  @media (pointer: coarse) {
    .more summary {
      min-height: var(--touch-target);
    }
  }
</style>
