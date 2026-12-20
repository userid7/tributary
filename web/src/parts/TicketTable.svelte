<script>
  import Avatar from '../ui/Avatar.svelte'
  import TicketKey from './TicketKey.svelte'
  import StatusLozenge from './StatusLozenge.svelte'
  import PriorityIcon from './PriorityIcon.svelte'
  import TicketTypeIcon from './TicketTypeIcon.svelte'
  import { api } from '../app/api.js'
  import { showValue } from '../app/ticketFieldValues.js'
  import { relativeTime, exactTime } from '../app/time.js'
  import { ticketPath, naturalOrder } from '../app/tickets.js'
  import { list as t } from '../app/strings/ticketList.js'

  // The ticket list as a data table (DESIGN 5.17, 5.25): 36 px rows, sortable headers with aria-sort.
  // rows: the summary rows of GET .../tickets. `sort` and `order` mark the sorted column; `onsort(key)`
  // is called by a header click (columns without a server sort are plain). Under 640 px each row stacks.
  // `fields` are the custom fields shown as extra columns. The list rows carry no custom values, so the
  // values of the rows on screen are read from each ticket (six at a time) when a column is on.
  let { rows, sort = 'rank', order = undefined, onsort = undefined, label = t.tableLabel, fields = [] } = $props()

  let values = $state({}) // ticket key to { field id: value }, or null when it could not be read
  const asked = new Set()

  async function fill(list) {
    for (let i = 0; i < list.length; i += 6)
      await Promise.all(
        list.slice(i, i + 6).map(async (r) => {
          const res = await api.get(`/api/spaces/${encodeURIComponent(r.space_key)}/tickets/${r.number}`)
          values[r.key] = res.ok ? Object.fromEntries((res.data.ticket?.fields ?? []).map((f) => [f.id, f.value])) : null
        }),
      )
  }

  $effect(() => {
    if (!fields.length) return
    const todo = rows.filter((r) => !asked.has(r.key))
    todo.forEach((r) => asked.add(r.key))
    if (todo.length) fill(todo)
  })

  const SORTABLE = new Set(['key', 'updated', 'priority', 'points'])
  const COLUMNS = ['key', 'type', 'title', 'status', 'assignee', 'priority', 'points', 'updated']
  let dir = $derived(order ?? naturalOrder[sort])
  const ariaSort = (c) => (sort === c ? (dir === 'asc' ? 'ascending' : 'descending') : onsort && SORTABLE.has(c) ? 'none' : undefined)
</script>

<div class="box">
  <table aria-label={label}>
    <thead>
      <tr>
        {#each COLUMNS as c (c)}
          <th scope="col" data-col={c} aria-sort={ariaSort(c)}>
            {#if onsort && SORTABLE.has(c)}
              <button type="button" class="sort" onclick={() => onsort(c)}>
                {t.columns[c]}
                {#if sort === c}
                  <svg class="arrow" data-dir={dir} width="12" height="12" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="square" aria-hidden="true"><path d="M4 6 L8 10 L12 6" /></svg>
                  <span class="sr">{dir === 'asc' ? t.sortedAsc : t.sortedDesc}</span>
                {/if}
              </button>
            {:else}
              {t.columns[c]}
            {/if}
          </th>
        {/each}
        {#each fields as f (f.id)}
          <th scope="col" data-col={`field-${f.id}`}>{f.name}</th>
        {/each}
      </tr>
    </thead>
    <tbody>
      {#each rows as r (r.id)}
        <tr>
          <td data-label={t.columns.key} data-col="key"><TicketKey ticketKey={r.key} /></td>
          <td data-label={t.columns.type} data-col="type"><TicketTypeIcon type={r.type} /></td>
          <td data-label={t.columns.title} data-col="title"><a class="title" href={ticketPath(r.space_key, r.number)}>{r.title}</a></td>
          <td data-label={t.columns.status} data-col="status"><StatusLozenge name={r.status.name} category={r.status.category} /></td>
          <td data-label={t.columns.assignee} data-col="assignee">
            {#if r.assignee}
              <span class="person"><Avatar name={r.assignee.display_name} decorative /> {r.assignee.display_name}</span>
            {:else}
              <span class="muted">{t.unassigned}</span>
            {/if}
          </td>
          <td data-label={t.columns.priority} data-col="priority"><PriorityIcon priority={r.priority} /></td>
          <td data-label={t.columns.points} data-col="points">
            {#if r.points != null}<span class="points">{r.points}</span>{:else}<span class="muted" aria-label={t.noPoints}>–</span>{/if}
          </td>
          <td data-label={t.columns.updated} data-col="updated"><span class="muted" title={exactTime(r.updated_at)}>{relativeTime(r.updated_at)}</span></td>
          {#each fields as f (f.id)}
            {@const v = values[r.key]}
            <td data-label={f.name} data-col={`field-${f.id}`}>
              {#if v === undefined}
                <span class="muted" role="status" aria-label={t.customLoading}>…</span>
              {:else if v === null}
                <span class="muted">{t.customFailed}</span>
              {:else if showValue(f.kind, v[f.id])}
                <span class:points={f.kind === 'number'}>{showValue(f.kind, v[f.id])}</span>
              {:else}
                <span class="muted" aria-label={t.customEmpty}>–</span>
              {/if}
            </td>
          {/each}
        </tr>
      {/each}
    </tbody>
  </table>
</div>

<style>
  .box {
    border: 1px solid var(--line);
    border-radius: var(--r-2);
    overflow-x: auto;
  }

  table {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
  }

  th {
    padding: var(--s-2) var(--s-3);
    background: var(--sunken);
    color: var(--ink-muted);
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    font-weight: 600;
    text-align: left;
    white-space: nowrap;
  }

  td {
    padding: var(--s-2) var(--s-3);
    border-top: 1px solid var(--line);
    vertical-align: middle;
  }

  td[data-col='title'] {
    width: 100%;
    min-width: 12rem;
  }

  .title {
    color: var(--ink);
    text-decoration: none;
    overflow-wrap: anywhere;
  }

  .title:hover {
    color: var(--action);
    text-decoration: underline;
  }

  .title:focus-visible,
  .sort:focus-visible {
    outline: 2px solid var(--action);
    outline-offset: 2px;
  }

  .sort {
    display: inline-flex;
    align-items: center;
    gap: var(--s-1);
    padding: 0;
    border: 0;
    background: transparent;
    color: inherit;
    font: inherit;
    cursor: pointer;
  }

  .sort:hover {
    color: var(--ink);
  }

  .arrow[data-dir='asc'] {
    transform: rotate(180deg);
  }

  .person {
    display: inline-flex;
    align-items: center;
    gap: var(--s-2);
    white-space: nowrap;
  }

  .muted {
    color: var(--ink-muted);
  }

  .points {
    font-family: var(--font-mono);
    font-size: var(--t-small);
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

  @media (max-width: 639px) {
    thead {
      display: none;
    }

    table,
    tbody,
    tr,
    td {
      display: block;
    }

    tr {
      padding: var(--s-2) 0;
      border-top: 1px solid var(--line);
    }

    tr:first-child {
      border-top: 0;
    }

    td {
      border-top: 0;
      padding: var(--s-1) var(--s-3);
    }

    td::before {
      content: attr(data-label);
      display: block;
      font-size: var(--t-small);
      color: var(--ink-muted);
    }

    td[data-col='key']::before,
    td[data-col='type']::before,
    td[data-col='title']::before {
      display: none;
    }
  }
</style>
