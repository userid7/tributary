<script>
  import { tick, untrack } from 'svelte'
  import SprintBox from './SprintBox.svelte'
  import SprintDialog from './SprintDialog.svelte'
  import CompleteSprintDialog from './CompleteSprintDialog.svelte'
  import TicketsHead from './TicketsHead.svelte'
  import EmptyState from '../ui/EmptyState.svelte'
  import ErrorState from '../ui/ErrorState.svelte'
  import Button from '../ui/Button.svelte'
  import Loading from '../ui/Loading.svelte'
  import { pushToast } from '../ui/toast.svelte.js'
  import { api } from '../app/api.js'
  import { session } from '../app/session.svelte.js'
  import { backlog as t } from '../app/strings/backlog.js'
  import { quick } from '../app/strings/quickCreate.js'
  import { watchCreateKey, createTicket } from '../app/tickets.js'
  import { quickCreate } from '../app/quickCreate.js'
  import { spaceApi, fetchTickets, sortSprints, activeSprint, totalsOf, today } from '../app/board.js'

  // The backlog (SPEC 17.8): the running sprint, the planned sprints, then the open tickets that are in no
  // sprint, each with its ticket count and points. Drag a row onto another box, or use its Move to menu;
  // the change shows at once and is rolled back with a message when the server refuses it. Editors create,
  // edit, start and complete sprints; viewers read. `sprints` is shared with the screen's gate.
  let { spaceKey, statuses, sprints = $bindable([]), canEdit } = $props()

  let tickets = $state([])
  let truncated = $state(false)
  let listStatus = $state('loading') // loading, ready, error
  let moveError = $state('')
  let announce = $state('')
  let moving = $state(false)
  let draggingKey = $state(null)
  let target = $state(null)
  let CreateDialog = $state(null)
  let createOpen = $state(false)
  let sprintOpen = $state(false)
  let completeOpen = $state(false)
  let dialog = $state({ mode: 'create', sprint: null })

  let enc = $derived(encodeURIComponent(spaceKey))
  let active = $derived(activeSprint(sprints))
  let open = $derived(sprints.filter((s) => s.state !== 'closed'))
  let planned = $derived(sprints.filter((s) => s.state === 'planned'))
  const inBox = (s) => tickets.filter((x) => (x.sprint ?? null) === (s?.id ?? null) && (s || x.status.category !== 'done'))
  let ticking = 0
  // Start and Complete sprint redraw the boxes; this is where focus goes once the tickets are back:
  // a started sprint's id (its Complete sprint button), or 'first' (the first box's heading).
  let focusNext = null

  async function loadTickets() {
    const mine = ++ticking
    listStatus = 'loading'
    const [openRes, activeRes] = await Promise.all([
      fetchTickets(spaceKey, { category: 'open' }),
      active ? fetchTickets(spaceKey, { sprint: 'active' }) : { ok: true, tickets: [], truncated: false },
    ])
    if (mine !== ticking) return
    if (!openRes.ok || !activeRes.ok) {
      listStatus = 'error'
      return
    }
    const seen = new Set(openRes.tickets.map((x) => x.id))
    // Epics group work; they are not work items, so they stay out of the backlog (they live under Epics).
    tickets = [...openRes.tickets, ...activeRes.tickets.filter((x) => !seen.has(x.id))].filter((x) => x.type !== 'epic')
    truncated = openRes.truncated
    listStatus = 'ready'
    if (focusNext) {
      const id = focusNext
      focusNext = null
      await tick()
      // On a phone the button sits in the box's "⋯" menu, so focus goes to the menu's button.
      const next = id === 'first' ? '.boxes h2' : `[data-drop="${id}"] header > button:last-of-type, [data-drop="${id}"] header .dots button`
      document.querySelector(next)?.focus()
    }
  }

  async function refreshSprints() {
    const res = await api.get(`${spaceApi(spaceKey)}/sprints`)
    if (res.ok) sprints = sortSprints(res.data.sprints)
    return res.ok
  }

  // Where a ticket can go: the other open sprints and the backlog.
  const targetsFor = (ticket) => [
    ...open.filter((s) => s.id !== ticket.sprint).map((s) => ({ id: String(s.id), label: t.moveTo(s.name) })),
    ...(ticket.sprint ? [{ id: 'backlog', label: t.moveToBacklog }] : []),
  ]

  async function moveTo(ticket, to) {
    const sprintId = to === 'backlog' ? null : Number(to)
    if (!canEdit || moving || (ticket.sprint ?? null) === sprintId) return
    const before = tickets
    moveError = ''
    moving = true
    tickets = before.map((x) => (x.id === ticket.id ? { ...x, sprint: sprintId } : x))
    const res = await api.patch(`${spaceApi(spaceKey)}/tickets/${ticket.number}`, { sprint_id: sprintId })
    moving = false
    if (!res.ok) {
      tickets = before
      moveError = res.status === 422 ? t.moveRefused(res.message) : t.moveFailed
      return
    }
    announce = t.moved(ticket.key, sprintId ? (sprints.find((s) => s.id === sprintId)?.name ?? '') : t.backlogTitle)
  }

  const focusRow = (key) => document.querySelector(`[data-item="${key}"] .move [aria-controls]`)?.focus()

  // A menu move takes the row (and its button) to another box: focus goes to the next row's menu button,
  // or the backlog heading when there is none. A refused move puts the row, and focus, back.
  async function menuMove(ticket, to) {
    const keys = inBox(open.find((s) => s.id === ticket.sprint) ?? null).map((x) => x.key)
    const next = keys[keys.indexOf(ticket.key) + 1]
    const moved = moveTo(ticket, to)
    await tick()
    if (next) focusRow(next)
    else document.querySelector('[data-drop="backlog"] h2')?.focus()
    await moved
    await tick()
    if (moveError) focusRow(ticket.key)
  }

  let dnd = $derived({
    enabled: canEdit && !moving,
    onstart: (key) => (draggingKey = key),
    ontarget: (x) => (target = x),
    ondrop: (x) => {
      const ticket = tickets.find((c) => c.key === draggingKey)
      if (ticket) moveTo(ticket, x.container)
    },
    onend: () => (draggingKey = null),
  })

  function openSprint(mode, sprint = null) {
    dialog = { mode, sprint }
    sprintOpen = true
  }

  async function saveSprint(values, { mode, sprint } = dialog) {
    const base = `${spaceApi(spaceKey)}/sprints`
    let res
    if (mode === 'create') res = await api.post(base, values)
    else {
      const changed = Object.keys(values).some((k) => (values[k] ?? '') !== (sprint[k] ?? ''))
      res = changed ? await api.patch(`${base}/${sprint.id}`, values) : { ok: true }
      if (res.ok && mode === 'start') res = await api.post(`${base}/${sprint.id}/start`)
    }
    if (!res.ok) return { ok: false, status: res.status, message: res.message }
    if (mode === 'start') {
      focusNext = sprint.id
      pushToast({ message: t.started(values.name ?? sprint.name), duration: 5000 })
    }
    await refreshSprints()
    return { ok: true }
  }

  // "Start today" on a sprint planned for later: the start date becomes today, then it starts. One with
  // no end date still needs it, so it goes to the dialog.
  async function startToday(sprint) {
    const starts_on = today()
    if (!sprint.ends_on) return openSprint('start', { ...sprint, starts_on })
    moveError = ''
    const res = await saveSprint({ starts_on }, { mode: 'start', sprint })
    if (!res.ok) {
      moveError = t.notStarted(res.status === 422 ? res.message : null)
      await refreshSprints()
    }
  }

  // The Create ticket row of a box: the ticket joins that sprint (or the backlog) and shows in the list at once.
  async function quickAdd(sprint, { title, type }) {
    const res = await quickCreate(spaceKey, { title, type, ...(sprint ? { sprint_id: sprint.id } : {}) })
    if (!res.ok) return res
    tickets = [...tickets, res.row]
    announce = quick.created(res.row.key, sprint ? sprint.name : t.backlogTitle)
    return { ok: true }
  }

  const openComplete = () => (completeOpen = true)

  async function complete(moveToId) {
    const res = await api.post(`${spaceApi(spaceKey)}/sprints/${active.id}/close`, { move_to: moveToId })
    if (!res.ok) return { ok: false, status: res.status, message: res.message }
    completeOpen = false
    focusNext = 'first'
    await refreshSprints()
    return { ok: true }
  }

  function openCreate() {
    if (!canEdit) return
    createOpen = true
    if (!CreateDialog) import('./CreateTicketDialog.svelte').then((m) => (CreateDialog = m.default))
  }

  $effect(() => watchCreateKey(openCreate))

  // The tickets load again when the running sprint changes (one was started or completed), not on every sprint edit.
  let activeId = $derived(active?.id ?? null)
  $effect(() => {
    activeId
    untrack(loadTickets)
  })
</script>

<TicketsHead {spaceKey} current="backlog" heading={t.heading}>
  {#if canEdit}
    <div class="actions">
      <Button onclick={() => openSprint('create')}>{t.createSprint}</Button>
      <Button variant="primary" onclick={openCreate}>{t.createTicket}</Button>
    </div>
  {/if}
</TicketsHead>
{#if moveError}
  <p class="alert" role="alert">
    {moveError}
    <Button variant="ghost" size="mini" onclick={() => (moveError = '')}>{t.dismiss}</Button>
  </p>
{/if}
{#if listStatus === 'loading'}
  <Loading variant="rows" label={t.loading} />
{:else if listStatus === 'error'}
  <ErrorState title={t.errorTitle} cause={t.error} action={{ label: t.retry, onclick: loadTickets }} />
{:else}
  {#if truncated}<p class="note">{t.tooMany(tickets.length)}</p>{/if}
  <div class="boxes">
    {#each open as s (s.id)}
      <SprintBox
        sprint={s}
        tickets={inBox(s)}
        {canEdit}
        {targetsFor}
        {dnd}
        {draggingKey}
        over={target?.container === String(s.id)}
        blockedBy={active && active.id !== s.id ? active.name : null}
        reportHref={`/s/${enc}/tickets/sprints/${s.id}`}
        onstart={() => openSprint('start', s)}
        onstartearly={() => startToday(s)}
        onedit={() => openSprint('edit', s)}
        oncomplete={openComplete}
        onmove={menuMove}
        onquick={(x) => quickAdd(s, x)}
      />
    {/each}
    <SprintBox tickets={inBox(null)} {canEdit} {targetsFor} {dnd} {draggingKey} over={target?.container === 'backlog'} onmove={menuMove} onquick={(x) => quickAdd(null, x)} />
  </div>
{/if}
<p class="sr" aria-live="polite">{announce}</p>

{#if CreateDialog}
  <CreateDialog bind:open={createOpen} {spaceKey} {statuses} me={session.user?.username} oncreate={(body) => createTicket(spaceKey, body)} />
{/if}
<SprintDialog bind:open={sprintOpen} mode={dialog.mode} sprint={dialog.sprint} onsubmit={saveSprint} />
{#if active}
  <CompleteSprintDialog bind:open={completeOpen} sprint={active} totals={totalsOf(inBox(active))} {planned} oncomplete={complete} />
{/if}

<style>
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-2);
  }

  .boxes {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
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
