<script>
  import { tick, untrack } from 'svelte'
  import SprintHeader from './SprintHeader.svelte'
  import Burndown from './Burndown.svelte'
  import CompleteSprintDialog from './CompleteSprintDialog.svelte'
  import TicketTable from './TicketTable.svelte'
  import Button from '../ui/Button.svelte'
  import EmptyState from '../ui/EmptyState.svelte'
  import ErrorState from '../ui/ErrorState.svelte'
  import Loading from '../ui/Loading.svelte'
  import { api } from '../app/api.js'
  import { report as t } from '../app/strings/sprintReport.js'
  import { spaceApi, fetchTickets, sortSprints, localDay } from '../app/board.js'

  // The sprint report (SPEC 17.8): the sprint header, the burndown chart and the sprint's tickets.
  // `sprints` is shared with the screen's gate; an editor can still complete a running sprint here.
  let { spaceKey, sprints = $bindable([]), canEdit, sprintId } = $props()

  let burn = $state(null)
  let burnStatus = $state('loading') // loading, ready, error, notstarted, nodates
  let rows = $state([])
  let rowsStatus = $state('loading') // loading, ready, error
  let rowsCause = $state('')
  let completeOpen = $state(false)

  let enc = $derived(encodeURIComponent(spaceKey))
  let sprint = $derived(sprints.find((s) => s.id === Number(sprintId)) ?? null)
  let id = $derived(sprint?.id ?? null)
  let state = $derived(sprint?.state ?? null)

  async function loadBurndown() {
    if (!sprint) return
    if (!sprint.starts_on || !sprint.ends_on) return (burnStatus = 'nodates')
    if (sprint.state === 'planned') return (burnStatus = 'notstarted')
    burnStatus = 'loading'
    // The server ends the series on the browser's own day; it refuses a day more than a day off its own (a wrong clock), then the plain call reads.
    const url = `${spaceApi(spaceKey)}/sprints/${sprint.id}/burndown`
    let res = await api.get(`${url}?today=${localDay()}`)
    if (res.status === 400) res = await api.get(url)
    if (res.ok) {
      burn = res.data
      burnStatus = 'ready'
    } else {
      burnStatus = 'error'
    }
  }

  async function loadRows() {
    rowsStatus = 'loading'
    const res = await fetchTickets(spaceKey, { sprint: String(sprintId), category: 'all' })
    rows = res.tickets ?? []
    rowsCause = res.cause ?? ''
    rowsStatus = res.ok ? 'ready' : 'error'
  }

  const openComplete = () => (completeOpen = true)

  async function complete(moveTo) {
    const res = await api.post(`${spaceApi(spaceKey)}/sprints/${sprint.id}/close`, { move_to: moveTo })
    if (!res.ok) return { ok: false, status: res.status, message: res.message }
    completeOpen = false
    const list = await api.get(`${spaceApi(spaceKey)}/sprints`)
    if (list.ok) sprints = sortSprints(list.data.sprints)
    await tick()
    document.querySelector('main h1')?.focus() // Complete sprint is gone
    return { ok: true }
  }

  // Loads again when the sprint changes state (completed here), not when its totals do.
  $effect(() => {
    id
    state
    untrack(() => {
      loadBurndown()
      loadRows()
    })
  })
</script>

{#if !sprint}
  <EmptyState title={t.missingTitle} cause={t.missing} action={{ label: t.backlog, href: `/s/${enc}/tickets/backlog` }} />
{:else}
  <SprintHeader {spaceKey} {sprint} totals={sprint.totals} {canEdit} current="Sprint report" oncomplete={openComplete} />
  <p class="back"><Button variant="ghost" size="mini" href={`/s/${enc}/tickets/backlog`}>{t.backlog}</Button></p>
  <Burndown {sprint} data={burn} totals={sprint.totals} status={burnStatus} onretry={loadBurndown} />
  <section class="tickets" aria-label={t.ticketsLabel}>
    <h2 class="heading">{t.ticketsTitle}</h2>
    {#if rowsStatus === 'loading'}
      <Loading variant="rows" label={t.loading} />
    {:else if rowsStatus === 'error'}
      <ErrorState title={t.errorTitle} cause={rowsCause || t.error} action={{ label: t.retry, onclick: loadRows }} />
    {:else if rows.length === 0}
      <EmptyState cause={t.empty} />
    {:else}
      <TicketTable {rows} label={t.ticketsLabel} />
    {/if}
  </section>
{/if}
{#if sprint}
  <CompleteSprintDialog bind:open={completeOpen} {sprint} totals={sprint.totals} planned={sprints.filter((s) => s.state === 'planned')} oncomplete={complete} />
{/if}

<style>
  .back {
    margin: 0;
    margin-left: calc(-1 * var(--s-2));
  }

  .tickets {
    display: flex;
    flex-direction: column;
    gap: var(--head-gap);
  }

  .heading {
    margin: 0;
    font-size: var(--t-h3);
    line-height: var(--t-h3-lh);
    font-weight: 600;
  }
</style>
