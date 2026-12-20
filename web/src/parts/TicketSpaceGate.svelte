<script>
  import TicketsFrame from './TicketsFrame.svelte'
  import EmptyState from '../ui/EmptyState.svelte'
  import ErrorState from '../ui/ErrorState.svelte'
  import Loading from '../ui/Loading.svelte'
  import { loadTicketSpace, canEditRole } from '../app/board.js'
  import { space as sp } from '../app/strings/spaces.js'
  import { gate as t } from '../app/strings/ticketGate.js'

  // The first load of the board, backlog and sprint report: the frame, the space, whether tickets are on,
  // the statuses and the sprints. Their own content is `view`, loaded in step (a function that answers
  // import('../parts/BoardView.svelte')) so the first load stays small; it gets the space and what was loaded.
  let { spaceKey, heading, view, sprintId = undefined } = $props()

  let status = $state('loading') // loading, missing, error, ready
  let space = $state(null)
  let enabled = $state(false)
  let statuses = $state([])
  let sprints = $state([])
  let View = $state(null)
  let canEdit = $derived(canEditRole(space))

  async function load(key) {
    status = 'loading'
    const r = await loadTicketSpace(key)
    status = r.status
    if (r.status === 'ready') ({ space, enabled, statuses, sprints } = r)
  }

  $effect(() => {
    load(spaceKey)
  })

  $effect(() => {
    view().then((m) => (View = m.default))
  })
</script>

<TicketsFrame {spaceKey} {canEdit} tree={status !== 'missing'}>
  {#if status === 'loading'}
    <Loading variant="rows" label={t.loading} />
  {:else if status === 'missing'}
    <EmptyState title={sp.notFoundTitle} cause={sp.notFound} action={{ label: sp.home, href: '/' }} />
  {:else if status === 'error'}
    <ErrorState title={t.errorTitle} cause={t.error} action={{ label: t.retry, onclick: () => load(spaceKey) }} />
  {:else if !enabled}
    <h1 class="plain">{heading}</h1>
    <EmptyState
      title={t.offTitle}
      cause={space.role === 'admin' ? t.offAdmin : t.offOther}
      action={space.role === 'admin' ? { label: t.openSettings, href: `/s/${encodeURIComponent(spaceKey)}/settings/tickets` } : undefined}
    />
  {:else if View}
    <View {spaceKey} {space} {statuses} bind:sprints {canEdit} {sprintId} />
  {/if}
</TicketsFrame>

<style>
  .plain {
    margin: 0;
    font-size: var(--t-title);
    line-height: var(--t-title-lh);
    letter-spacing: var(--t-title-ls);
    font-weight: 700;
  }
</style>
