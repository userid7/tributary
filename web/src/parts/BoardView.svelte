<script>
  import SprintHeader from './SprintHeader.svelte'
  import TicketsNav from './TicketsNav.svelte'
  import BoardColumn from './BoardColumn.svelte'
  import BoardFilters from './BoardFilters.svelte'
  import ColumnTabs from './ColumnTabs.svelte'
  import CompleteSprintDialog from './CompleteSprintDialog.svelte'
  import EmptyState from '../ui/EmptyState.svelte'
  import ErrorState from '../ui/ErrorState.svelte'
  import Button from '../ui/Button.svelte'
  import Loading from '../ui/Loading.svelte'
  import { tick } from 'svelte'
  import { api } from '../app/api.js'
  import { go, route } from '../app/router.svelte.js'
  import { session } from '../app/session.svelte.js'
  import { board as t } from '../app/strings/board.js'
  import { quick } from '../app/strings/quickCreate.js'
  import { filtersFromSearch, searchFromFilters, watchCreateKey, createTicket } from '../app/tickets.js'
  import { quickCreate } from '../app/quickCreate.js'
  import { spaceApi, fetchTickets, activeSprint, sortSprints, moveBody, applyMove, menuTarget } from '../app/board.js'

  // The board (SPEC 17.8): the active sprint's tickets, or every open ticket when no sprint runs, in one
  // column per status. Drag a card (mouse or touch) or use its Move menu; the move is shown at once and
  // rolled back with a message when the server refuses it. `sprints` is shared with the screen's gate.
  let { spaceKey, space, statuses, sprints = $bindable([]), canEdit } = $props()

  let tickets = $state([])
  let truncated = $state(false)
  let listStatus = $state('loading') // loading, ready, error
  let listMessage = $state('')
  let moveError = $state('')
  let announce = $state('')
  let moving = $state(false)
  let draggingKey = $state(null)
  let target = $state(null)
  let phoneColumn = $state(null)
  let CreateDialog = $state(null)
  let createOpen = $state(false)
  let completeOpen = $state(false)

  let enc = $derived(encodeURIComponent(spaceKey))
  let active = $derived(activeSprint(sprints))
  let activeId = $derived(active?.id ?? null)
  let filters = $derived(filtersFromSearch(route.search))
  let narrowed = $derived(Boolean(filters.assignee || filters.type || filters.label || filters.epic))
  let selected = $derived(statuses.some((s) => s.id === phoneColumn) ? phoneColumn : statuses[0]?.id)
  let ticking = 0 // the newest board request; an older answer is dropped

  async function refreshSprints() {
    const res = await api.get(`${spaceApi(spaceKey)}/sprints`)
    if (res.ok) sprints = sortSprints(res.data.sprints)
  }

  async function loadBoard(f, sprintRunning) {
    const mine = ++ticking
    listStatus = 'loading'
    const q = new URLSearchParams(sprintRunning ? { sprint: 'active' } : { category: 'open' })
    for (const k of ['assignee', 'type', 'label', 'epic']) if (f[k]) q.set(k, f[k])
    const res = await fetchTickets(spaceKey, q)
    if (mine !== ticking) return
    if (res.ok) {
      tickets = res.tickets
      truncated = res.truncated
      listStatus = 'ready'
    } else {
      listMessage = res.message
      listStatus = 'error'
    }
  }

  async function move(ticket, statusId, index) {
    const to = statuses.find((s) => s.id === statusId)
    if (!canEdit || !to || moving) return
    const before = tickets
    const after = applyMove(before, ticket, to, index)
    const col = (list) => list.filter((x) => x.status.id === statusId).map((x) => x.id).join()
    if (ticket.status.id === statusId && col(before) === col(after)) return // dropped where it already is
    moveError = ''
    moving = true
    tickets = after
    const res = await api.post(`${spaceApi(spaceKey)}/tickets/${ticket.number}/move`, moveBody(before, ticket, statusId, index))
    moving = false
    if (!res.ok) {
      tickets = before
      moveError = res.status === 422 ? t.moveRefused(res.message) : t.moveFailed
      return
    }
    const now = after.filter((x) => x.status.id === statusId)
    announce = t.moved(ticket.key, to.name, now.findIndex((x) => x.id === ticket.id) + 1, now.length)
    if (active && ticket.status.category !== to.category) refreshSprints()
  }

  let dnd = $derived({
    enabled: canEdit && !moving,
    onstart: (key) => (draggingKey = key),
    ontarget: (x) => (target = x),
    ondrop: (x) => {
      const ticket = tickets.find((c) => c.key === draggingKey)
      if (ticket) move(ticket, Number(x.container), x.index)
    },
    onend: () => (draggingKey = null),
  })

  // The menu move redraws the card (in another column it is a new one), so focus goes to its Move button
  // again. On a phone that card may be in a hidden column: then the column tab takes focus.
  function focusCard(key) {
    const button = document.querySelector(`[data-item="${key}"] .move [aria-controls]`)
    button?.focus()
    if (!button || document.activeElement !== button) document.querySelector('.tools [aria-pressed="true"]')?.focus()
  }

  async function onmove(ticket, action, id) {
    const moved = move(ticket, ...menuTarget(tickets, ticket, action, id))
    await tick()
    focusCard(ticket.key)
    await moved
    await tick()
    if (document.activeElement === document.body) focusCard(ticket.key) // rolled back
  }
  const change = (next) => go(`/s/${enc}/tickets/board${searchFromFilters(next)}`, { replace: true })
  const clear = () => change({ category: 'open' })

  function openCreate() {
    if (!canEdit) return
    createOpen = true
    if (!CreateDialog) import('./CreateTicketDialog.svelte').then((m) => (CreateDialog = m.default))
  }

  // The Create ticket row of a column: the ticket starts in that status, in the running sprint if there is one.
  async function quickAdd(status, { title, type }) {
    const res = await quickCreate(spaceKey, { title, type, status_id: status.id, ...(active ? { sprint_id: active.id } : {}) })
    if (!res.ok) return res
    tickets = [...tickets, res.row]
    announce = quick.created(res.row.key, status.name)
    return { ok: true }
  }

  // With no sprint running the board lists open tickets only, so a Done column would not show what was created in it.
  const quickIn = (status) => (active || status.category !== 'done' ? (x) => quickAdd(status, x) : undefined)

  const openComplete = () => (completeOpen = true)

  async function complete(moveTo) {
    const res = await api.post(`${spaceApi(spaceKey)}/sprints/${active.id}/close`, { move_to: moveTo })
    if (!res.ok) return { ok: false, status: res.status, message: res.message }
    completeOpen = false
    await refreshSprints()
    await tick()
    document.querySelector('main h1')?.focus() // Complete sprint is gone
    return { ok: true }
  }

  $effect(() => watchCreateKey(openCreate))

  $effect(() => {
    loadBoard(filters, activeId !== null)
  })
</script>

<SprintHeader
  {spaceKey}
  sprint={active}
  totals={active ? active.totals : null}
  {canEdit}
  current={t.heading}
  oncomplete={openComplete}
  oncreate={openCreate}
  reportHref={active ? `/s/${enc}/tickets/sprints/${active.id}` : undefined}
/>
<TicketsNav {spaceKey} current="board" />
{#if moveError}
  <p class="alert" role="alert">
    {moveError}
    <Button variant="ghost" size="mini" onclick={() => (moveError = '')}>{t.dismiss}</Button>
  </p>
{/if}
<!-- On a phone Filters is the first item of the column tab row (DESIGN 7.1 P9). -->
<div class="tools">
  <BoardFilters {spaceKey} {filters} onchange={change} onclear={narrowed ? clear : undefined} />
  {#if listStatus === 'ready' && tickets.length}
    <ColumnTabs items={statuses.map((s) => ({ id: s.id, name: s.name, count: tickets.filter((x) => x.status.id === s.id).length }))} current={selected} onselect={(id) => (phoneColumn = id)} />
  {/if}
</div>
{#if listStatus === 'loading'}
  <Loading variant="rows" label={t.loading} />
{:else if listStatus === 'error'}
  <ErrorState
    title={t.errorTitle}
    cause={listMessage ? t.filterError(listMessage) : t.error}
    action={listMessage ? { label: t.clearFilters, onclick: clear } : { label: t.retry, onclick: () => loadBoard(filters, activeId !== null) }}
  />
{:else if tickets.length === 0}
  {#if narrowed}
    <EmptyState cause={t.filteredEmpty} action={{ label: t.clearFilters, onclick: clear }} />
  {:else if active}
    <EmptyState title={t.emptyTitle} cause={t.emptySprint} action={{ label: t.openBacklog, href: `/s/${enc}/tickets/backlog` }} />
  {:else}
    <EmptyState title={t.emptyTitle} cause={canEdit ? t.emptyOpen : t.emptyViewer} action={canEdit ? { label: t.createTicket, variant: 'primary', onclick: openCreate } : undefined} />
  {/if}
{:else}
  {#if truncated}<p class="note">{t.tooMany(tickets.length)}</p>{/if}
  <div class="board" role="group" aria-label={t.heading}>
    {#each statuses as s (s.id)}
      <BoardColumn
        status={s}
        tickets={tickets.filter((x) => x.status.id === s.id)}
        {statuses}
        canMove={canEdit}
        {dnd}
        {draggingKey}
        dropIndex={target && Number(target.container) === s.id ? target.index : null}
        phoneHidden={s.id !== selected}
        {onmove}
        onquick={quickIn(s)}
      />
    {/each}
  </div>
{/if}
<p class="sr" aria-live="polite">{announce}</p>

{#if CreateDialog}
  <CreateDialog bind:open={createOpen} {spaceKey} {statuses} me={session.user?.username} oncreate={(body) => createTicket(spaceKey, body)} />
{/if}
{#if active}
  <CompleteSprintDialog bind:open={completeOpen} sprint={active} totals={active.totals} planned={sprints.filter((s) => s.state === 'planned')} oncomplete={complete} />
{/if}

<style>
  .tools {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
  }

  @media (max-width: 639px) {
    .tools {
      flex-direction: row;
      align-items: center;
      gap: var(--s-1);
    }
  }

  .board {
    display: flex;
    align-items: flex-start;
    gap: var(--s-3);
    overflow-x: auto;
    padding-bottom: var(--s-8);
  }

  .alert {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    margin: 0;
    color: var(--del-ink);
    font-size: var(--t-ui);
  }

  .note {
    margin: 0;
    color: var(--ink-muted);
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
</style>
