<script>
  import Avatar from '../ui/Avatar.svelte'
  import TicketKey from './TicketKey.svelte'
  import BlockedMark from './BlockedMark.svelte'
  import StatusLozenge from './StatusLozenge.svelte'
  import PriorityIcon from './PriorityIcon.svelte'
  import TicketTypeIcon from './TicketTypeIcon.svelte'
  import { showValue } from '../app/ticketFieldValues.js'
  import { relativeTime, exactTime } from '../app/time.js'
  import { ticketPath, naturalOrder } from '../app/tickets.js'
  import { narrow } from '../app/viewport.svelte.js'
  import { list as t } from '../app/strings/ticketList.js'
  import { bulk as b } from '../app/strings/ticketBulk.js'

  // The ticket list as a data table (DESIGN 5.17, 5.25): 36 px rows, sortable headers with aria-sort.
  // rows: the summary rows of GET .../tickets. `sort` and `order` mark the sorted column; `onsort(key)`
  // is called by a header click (columns without a server sort are plain). Under 800 px (`narrow`) it is a
  // list instead: one compact row per ticket, the whole row a link; Points, Updated and custom fields stay
  // on the ticket (DESIGN 5.25, phone list). `compact` forces either layout (the Showcase); it defaults to `narrow`.
  // `fields` are the custom fields shown as extra columns; each row carries its set values in `r.fields`.
  // Bulk edit (SPEC 17.6e): with `canEdit` and `onchanged` each row gets a checkbox and the table one in the header for
  // the rows shown; the bar after the list (sticky at the bottom of the screen) loads with the first selection (`spaceKey` names the space it changes) and Escape
  // clears the selection. `onchanged()` is called after the server changed tickets so the list loads again. Without
  // them there are no boxes (My tickets, the sprint report).
  let { rows, sort = 'rank', order = undefined, onsort = undefined, label = t.tableLabel, fields = [], compact = undefined, spaceKey = undefined, canEdit = false, onchanged = undefined } = $props()

  let selected = $state([])
  let Bar = $state(null)
  let picked = $derived(rows.filter((r) => selected.includes(r.id)))
  let boxes = $derived(canEdit && Boolean(onchanged))

  // Rows that leave the list (a filter, a reload) leave the selection.
  $effect(() => {
    if (selected.some((id) => !rows.some((r) => r.id === id))) selected = picked.map((r) => r.id)
  })

  $effect(() => {
    if (selected.length && !Bar) import('./TicketBulkBar.svelte').then((m) => (Bar = m.default))
  })

  function toggle(id) {
    selected = selected.includes(id) ? selected.filter((x) => x !== id) : [...selected, id]
  }
  const toggleAll = (on) => (selected = on ? rows.map((r) => r.id) : [])

  // An open menu takes the Escape first (it closes itself); the next one clears the selection.
  function onkeydown(e) {
    if (e.key === 'Escape' && selected.length && !document.querySelector('.bulk-bar [aria-expanded="true"]')) selected = []
  }

  // Said when the count changes: the first time it also says where the actions are (the bar sits after the list).
  let said = $state('')
  let was = 0
  $effect(() => {
    const n = selected.length
    said = n ? (was ? b.selected(n) : b.selectedFirst(n)) : ''
    was = n
  })

  const chosen = (r) => selected.includes(r.id)
  let every = $derived(rows.length > 0 && rows.every(chosen))
  let any = $derived(rows.some(chosen))

  const valueOf = (r, id) => r.fields?.find((f) => f.id === id)?.value

  const SORTABLE = new Set(['key', 'updated', 'priority', 'points'])
  const COLUMNS = ['key', 'type', 'title', 'status', 'assignee', 'priority', 'points', 'updated']
  let dir = $derived(order ?? naturalOrder[sort])
  const ariaSort = (c) => (sort === c ? (dir === 'asc' ? 'ascending' : 'descending') : onsort && SORTABLE.has(c) ? 'none' : undefined)
</script>

<svelte:window {onkeydown} />

{#if compact ?? narrow.on}
  <ul class="rows" aria-label={label}>
    {#each rows as r (r.id)}
      <li class="row">
        <div class="head">
          {#if boxes}<label class="pick"><input type="checkbox" checked={chosen(r)} aria-label={b.selectRow(r.key)} onchange={() => toggle(r.id)} /></label>{/if}
          <TicketTypeIcon type={r.type} />
          <TicketKey ticketKey={r.key} />
          {#if r.blocked_by?.length}<BlockedMark keys={r.blocked_by} />{/if}
        </div>
        <a class="row-title" href={ticketPath(r.space_key, r.number)}>{r.title}</a>
        <div class="side">
          <StatusLozenge name={r.status.name} category={r.status.category} />
          <div class="who">
            <PriorityIcon priority={r.priority} word />
            {#if r.assignee}
              <Avatar name={r.assignee.display_name} />
            {:else}
              <span class="nobody" role="img" aria-label={t.unassigned} title={t.unassigned}>?</span>
            {/if}
          </div>
        </div>
      </li>
    {/each}
  </ul>
{:else}
<div class="box">
  <table aria-label={label}>
    <thead>
      <tr>
        {#if boxes}
          <th scope="col" data-col="select"><label class="pick"><input type="checkbox" checked={every} indeterminate={any && !every} aria-label={b.selectAll} onchange={(e) => toggleAll(e.currentTarget.checked)} /></label></th>
        {/if}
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
          {#if boxes}
            <td data-col="select"><label class="pick"><input type="checkbox" checked={chosen(r)} aria-label={b.selectRow(r.key)} onchange={() => toggle(r.id)} /></label></td>
          {/if}
          <td data-label={t.columns.key} data-col="key"><TicketKey ticketKey={r.key} /></td>
          <td data-label={t.columns.type} data-col="type"><TicketTypeIcon type={r.type} /></td>
          <td data-label={t.columns.title} data-col="title"
            ><a class="title" href={ticketPath(r.space_key, r.number)}>{r.title}</a>{#if r.blocked_by?.length}<span class="mark"><BlockedMark keys={r.blocked_by} /></span>{/if}</td
          >
          <td data-label={t.columns.status} data-col="status"><StatusLozenge name={r.status.name} category={r.status.category} /></td>
          <td data-label={t.columns.assignee} data-col="assignee">
            {#if r.assignee}
              <span class="person"><Avatar name={r.assignee.display_name} decorative /> {r.assignee.display_name}</span>
            {:else}
              <span class="muted">{t.unassigned}</span>
            {/if}
          </td>
          <td data-label={t.columns.priority} data-col="priority"><PriorityIcon priority={r.priority} word /></td>
          <td data-label={t.columns.points} data-col="points">
            {#if r.points != null}<span class="points">{r.points}</span>{:else}<span class="muted" aria-label={t.noPoints}>–</span>{/if}
          </td>
          <td data-label={t.columns.updated} data-col="updated"><span class="muted" title={exactTime(r.updated_at)}>{relativeTime(r.updated_at)}</span></td>
          {#each fields as f (f.id)}
            {@const v = showValue(f.kind, valueOf(r, f.id))}
            <td data-label={f.name} data-col={`field-${f.id}`}>
              {#if v}
                <span class:points={f.kind === 'number'}>{v}</span>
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
{/if}
{#if Bar && picked.length}
  <div class="bulk-bar"><Bar {spaceKey} rows={picked} onclear={() => (selected = [])} ondone={onchanged} /></div>
{/if}
<p class="sr" role="status">{said}</p>

<style>
  .bulk-bar {
    position: sticky;
    bottom: 0;
    z-index: 2;
    margin-top: var(--s-3);
  }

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

  .mark {
    margin-inline-start: var(--s-2);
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

  .pick {
    position: relative;
    z-index: 1;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: var(--btn-h);
    min-height: var(--btn-h);
    cursor: pointer;
  }

  .pick input {
    width: var(--s-4);
    height: var(--s-4);
    margin: 0;
    accent-color: var(--action);
    cursor: pointer;
  }

  .pick input:focus-visible {
    outline: 2px solid var(--action);
    outline-offset: 2px;
  }

  @media (pointer: coarse) {
    .pick {
      min-width: var(--touch-target);
      min-height: var(--touch-target);
    }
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

  /* The phone list: a grid of key and title on the left, status and priority and person on the right. The
     title link covers the row, so the whole row is the tap target (72 px or more). */
  .rows {
    margin: 0;
    padding: 0;
    list-style: none;
    border: 1px solid var(--line);
    border-radius: var(--r-2);
  }

  .row {
    position: relative;
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    column-gap: var(--s-3);
    row-gap: var(--s-1);
    align-items: start;
    min-height: var(--row-phone-h);
    padding: var(--s-3);
    border-top: 1px solid var(--line);
  }

  .row:first-child {
    border-top: 0;
  }

  .head {
    display: flex;
    align-items: center;
    gap: var(--s-2);
  }

  .row-title {
    grid-column: 1;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
    color: var(--ink);
    text-decoration: none;
    overflow-wrap: anywhere;
  }

  .row-title::after {
    content: '';
    position: absolute;
    inset: 0;
  }

  .row-title:focus-visible::after {
    outline: 2px solid var(--action);
    outline-offset: -2px;
  }

  .side {
    grid-column: 2;
    grid-row: 1 / span 2;
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: var(--s-2);
  }

  .who {
    display: flex;
    align-items: center;
    gap: var(--s-2);
  }

  .nobody {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: var(--avatar-sm);
    height: var(--avatar-sm);
    border: 1px dashed var(--line-strong);
    border-radius: var(--r-2);
    color: var(--ink-muted);
    font-size: var(--t-small);
    line-height: 1;
  }
</style>
