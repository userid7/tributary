<script>
  import Header from '../parts/Header.svelte'
  import EmptyState from '../ui/EmptyState.svelte'
  import ErrorState from '../ui/ErrorState.svelte'
  import Button from '../ui/Button.svelte'
  import Loading from '../ui/Loading.svelte'
  import Select from '../ui/Select.svelte'
  import { api } from '../app/api.js'
  import { go, route } from '../app/router.svelte.js'
  import { session, logOut } from '../app/session.svelte.js'
  import { toggleTheme, theme } from '../app/theme.svelte.js'
  import { bar } from '../app/strings/bar.js'
  import { space as sp } from '../app/strings/spaces.js'
  import { list as lt, filters as ft, mine as t } from '../app/strings/ticketList.js'
  import { filtersFromSearch, searchFromFilters, apiQuery, nextSort } from '../app/tickets.js'

  // My tickets (SPEC 17.8): tickets assigned to you in every space you can see, newest change first.
  let status = $state('loading') // loading, ready, error
  let rows = $state([])
  let nextCursor = $state(null)
  let moreBusy = $state(false)
  let moreFailed = $state(false)
  let Table = $state(null)
  let ticking = 0

  let filters = $derived(filtersFromSearch(route.search))
  const categoryOptions = Object.entries(ft.categories).map(([value, label]) => ({ value, label }))
  // Only the category, sort and order reach the server for this list.
  const query = (f, cursor) => apiQuery({ category: f.category, sort: f.sort, order: f.order }, cursor)
  const change = (next) => go(`/tickets${searchFromFilters(next)}`, { replace: true })

  async function load(f) {
    const mine = ++ticking
    status = 'loading'
    const res = await api.get(`/api/tickets/mine${query(f)}`)
    if (mine !== ticking) return
    if (res.ok) {
      rows = res.data.tickets
      nextCursor = res.data.next_cursor
      moreFailed = false
      status = 'ready'
      if (!Table && rows.length) import('../parts/TicketTable.svelte').then((m) => (Table = m.default))
    } else {
      status = 'error'
    }
  }

  async function loadMore() {
    moreBusy = true
    moreFailed = false
    const mine = ticking
    const res = await api.get(`/api/tickets/mine${query(filters, nextCursor)}`)
    moreBusy = false
    if (mine !== ticking) return
    if (res.ok) {
      rows = [...rows, ...res.data.tickets]
      nextCursor = res.data.next_cursor
    } else {
      moreFailed = true
    }
  }

  $effect(() => {
    load(filters)
  })
</script>

<Header
  name={session.user?.display_name}
  profileHref="/profile"
  adminHref={session.user?.is_site_admin ? '/admin/users' : undefined}
  adminLabel={bar.admin}
  logoutLabel={sp.logout}
  onlogout={logOut}
  ontheme={toggleTheme}
  themeLabel={theme.current === 'dark' ? bar.toLight : bar.toDark}
/>
<main class="main">
  <a class="back" href="/">{t.back}</a>
  <h1 class="title">{t.heading}</h1>
  <div class="filter">
    <Select label={ft.category} options={categoryOptions} value={filters.category} onchange={(e) => change({ ...filters, category: e.currentTarget.value })} />
  </div>
  {#if status === 'loading'}
    <Loading variant="rows" label={t.loading} />
  {:else if status === 'error'}
    <ErrorState title={t.errorTitle} cause={t.error} action={{ label: lt.retry, onclick: () => load(filters) }} />
  {:else if rows.length === 0}
    {#if filters.category === 'open'}
      <EmptyState cause={t.empty} />
    {:else}
      <EmptyState cause={lt.filteredEmpty} action={{ label: lt.clearFilters, onclick: () => change({ category: 'open' }) }} />
    {/if}
  {:else if Table}
    <Table {rows} label={t.tableLabel} sort={filters.sort ?? 'updated'} order={filters.order} onsort={(key) => change(nextSort(filters, key, 'updated'))} />
    {#if moreFailed}<p class="more-error" role="alert">{lt.moreFailed}</p>{/if}
    {#if nextCursor}
      <div class="more"><Button loading={moreBusy} onclick={loadMore}>{moreBusy ? lt.loadingMore : lt.loadMore}</Button></div>
    {/if}
  {/if}
</main>

<style>
  .main {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
    padding: var(--main-pad-top) var(--main-pad-x);
  }

  .back {
    align-self: flex-start;
    font-size: var(--t-ui);
    color: var(--action);
  }

  .title {
    margin: 0;
    font-size: var(--t-title);
    line-height: var(--t-title-lh);
    letter-spacing: var(--t-title-ls);
    font-weight: 700;
  }

  .filter {
    max-width: 14rem;
  }

  .more {
    display: flex;
  }

  .more-error {
    margin: 0;
    font-size: var(--t-small);
    color: var(--del-ink);
  }

  /* The chosen value names itself on the desktop (DESIGN 7.1 D4). */
  @media (min-width: 800px) {
    .filter :global(.label) {
      position: absolute;
      width: 1px;
      height: 1px;
      overflow: hidden;
      clip-path: inset(50%);
      white-space: nowrap;
    }
  }

  @media (max-width: 639px) {
    .title {
      font-size: var(--t-h2);
      line-height: var(--t-h2-lh);
      letter-spacing: var(--t-h2-ls);
    }

    .main {
      padding-left: var(--main-pad-x-mobile);
      padding-right: var(--main-pad-x-mobile);
    }
  }
</style>
