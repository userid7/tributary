<script>
  import { onDestroy, untrack } from 'svelte'
  import AuditFilters from './AuditFilters.svelte'
  import Button from '../ui/Button.svelte'
  import EmptyState from '../ui/EmptyState.svelte'
  import ErrorState from '../ui/ErrorState.svelte'
  import Loading from '../ui/Loading.svelte'
  import { api } from '../app/api.js'
  import { narrow } from '../app/viewport.svelte.js'
  import { filters as ft, states as t } from '../app/strings/audit.js'

  // Fetched alongside the first events, not in the first load: keeps AdminAudit under budget (FRONTEND rule 11).
  const table = import('./AuditTable.svelte')

  let { endpoint, showSpace = true, spaces = [], enabled = true } = $props()

  let status = $state('loading')
  let events = $state([])
  let nextCursor = $state(null)
  let action = $state('')
  let actor = $state('')
  let space = $state('')
  let from = $state('')
  let to = $state('')
  let loadingMore = $state(false)
  let loadMoreError = $state(false)

  let searchTimer = null
  let seq = 0

  function dateToUnix(str, endOfDay) {
    if (!str) return null
    const parts = str.split('-').map(Number)
    if (parts.length !== 3 || parts.some(Number.isNaN)) return null
    const [y, m, d] = parts
    const dt = endOfDay
      ? new Date(y, m - 1, d, 23, 59, 59)
      : new Date(y, m - 1, d, 0, 0, 0)
    return Math.floor(dt.getTime() / 1000)
  }

  function buildUrl(base, cursor = null) {
    const params = new URLSearchParams()
    if (action) params.set('action', action)
    const a = actor.trim()
    if (a) params.set('actor', a)
    if (showSpace && space) params.set('space', space)
    const fromUnix = dateToUnix(from, false)
    if (fromUnix !== null) params.set('from', String(fromUnix))
    const toUnix = dateToUnix(to, true)
    if (toUnix !== null) params.set('to', String(toUnix))
    if (cursor) params.set('cursor', cursor)
    const qs = params.toString()
    return qs ? `${base}?${qs}` : base
  }

  async function load(base = endpoint) {
    if (!enabled || !base) return
    const id = ++seq
    status = 'loading'
    loadMoreError = false
    const res = await api.get(buildUrl(base))
    if (id !== seq) return
    if (res.ok) {
      events = res.data.events
      nextCursor = res.data.next_cursor ?? null
      status = 'ready'
    } else {
      status = 'error'
    }
  }

  async function loadMore() {
    if (!nextCursor || loadingMore) return
    loadingMore = true
    loadMoreError = false
    const res = await api.get(buildUrl(endpoint, nextCursor))
    loadingMore = false
    if (res.ok) {
      events = [...events, ...res.data.events]
      nextCursor = res.data.next_cursor ?? null
    } else {
      loadMoreError = true
    }
  }

  function scheduleActorSearch() {
    clearTimeout(searchTimer)
    searchTimer = setTimeout(() => {
      load()
    }, 150)
  }

  function applyFilters() {
    clearTimeout(searchTimer)
    load()
  }

  function clearFilters() {
    clearTimeout(searchTimer)
    action = ''
    actor = ''
    space = ''
    from = ''
    to = ''
    load()
  }

  let hasFilters = $derived(
    Boolean(action || actor.trim() || (showSpace && space) || from || to),
  )

  $effect(() => {
    const target = endpoint
    if (!enabled || !target) return
    untrack(() => load(target))
  })

  onDestroy(() => clearTimeout(searchTimer))
</script>

{#snippet fields(inSheet)}
  <AuditFilters
    bind:action
    bind:actor
    bind:space
    bind:from
    bind:to
    {spaces}
    {showSpace}
    hasFilters={!inSheet && hasFilters}
    onchange={applyFilters}
    oninput={scheduleActorSearch}
    onclear={clearFilters}
  />
{/snippet}

<div class="panel">
  <!-- Under 800 px the fields sit behind the Filters button, as on the ticket list (DESIGN 7.1 P13). -->
  {#if narrow.on}
    {#await import('./FilterSheet.svelte') then { default: FilterSheet }}
      <FilterSheet filters={{ action, actor: actor.trim(), space: showSpace ? space : '', from, to }} label={ft.label} onclear={hasFilters ? clearFilters : undefined}>
        {@render fields(true)}
      </FilterSheet>
    {/await}
  {:else}
    {@render fields(false)}
  {/if}

  {#if status === 'loading'}
    <Loading variant="rows" label={t.loading} />
  {:else if status === 'error'}
    <ErrorState
      title={t.errorTitle}
      cause={t.error}
      action={{ label: t.retry, onclick: () => load() }}
    />
  {:else if events.length === 0}
    {#if hasFilters}
      <EmptyState
        title={t.emptyFilteredTitle}
        cause={t.emptyFiltered}
        action={{ label: t.clearFilters, onclick: clearFilters }}
      />
    {:else}
      <EmptyState title={t.emptyTitle} cause={t.empty} />
    {/if}
  {:else}
    {#await table}
      <Loading variant="rows" label={t.loading} />
    {:then { default: AuditTable }}
      <AuditTable {events} {showSpace} />
    {:catch}
      <ErrorState title={t.errorTitle} cause={t.error} />
    {/await}

    {#if loadMoreError}
      <ErrorState cause={t.loadMoreError} action={{ label: t.retry, onclick: loadMore }} />
    {:else if nextCursor}
      <div class="more">
        <Button variant="secondary" loading={loadingMore} onclick={loadMore}>
          {loadingMore ? t.loadingMore : t.loadMore}
        </Button>
      </div>
    {:else}
      <p class="end">{t.endOfLog}</p>
    {/if}
  {/if}
</div>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
  }

  .more {
    display: flex;
    justify-content: flex-start;
  }

  .end {
    margin: 0;
    font-size: var(--t-small);
    color: var(--ink-muted);
  }
</style>
