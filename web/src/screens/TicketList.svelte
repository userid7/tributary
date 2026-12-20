<script>
  import Header from '../parts/Header.svelte'
  import TicketsNav from '../parts/TicketsNav.svelte'
  import SpaceTree from '../parts/SpaceTree.svelte'
  import EmptyState from '../ui/EmptyState.svelte'
  import ErrorState from '../ui/ErrorState.svelte'
  import Button from '../ui/Button.svelte'
  import Loading from '../ui/Loading.svelte'
  import { api } from '../app/api.js'
  import { go, route } from '../app/router.svelte.js'
  import { session, logOut } from '../app/session.svelte.js'
  import { toggleTheme, theme } from '../app/theme.svelte.js'
  import { bar } from '../app/strings/bar.js'
  import { space as sp } from '../app/strings/spaces.js'
  import { list as t } from '../app/strings/ticketList.js'
  import { filtersFromSearch, searchFromFilters, apiQuery, isFiltered, nextSort, watchCreateKey, createTicket } from '../app/tickets.js'

  let { params } = $props()

  let status = $state('loading') // loading, missing, error, ready
  let space = $state(null)
  let enabled = $state(false)
  let statuses = $state([])
  let fields = $state([])
  let columns = $state([])
  let rows = $state([])
  let nextCursor = $state(null)
  let listStatus = $state('loading') // loading, ready, error
  let listMessage = $state('')
  let moreBusy = $state(false)
  let moreFailed = $state(false)
  let Filters = $state(null)
  let Table = $state(null)
  let CreateDialog = $state(null)
  let createOpen = $state(false)

  let enc = $derived(encodeURIComponent(params.key))
  let path = $derived(`/s/${enc}/tickets`)
  let canEdit = $derived(space?.role === 'admin' || space?.role === 'editor')
  let filters = $derived(filtersFromSearch(route.search))
  let narrowed = $derived(isFiltered(filters))
  let ticking = 0 // the newest list request; an older answer is dropped

  async function loadBase(key) {
    status = 'loading'
    const base = `/api/spaces/${encodeURIComponent(key)}`
    const [sres, tres] = await Promise.all([api.get(base), api.get(`${base}/tickets/settings`)])
    if (!sres.ok) {
      status = sres.status === 404 ? 'missing' : 'error'
      return
    }
    space = sres.data.space
    if (!tres.ok) {
      status = 'error'
      return
    }
    enabled = tres.data.enabled
    if (enabled) {
      const [res, fres] = await Promise.all([api.get(`${base}/ticket-statuses`), api.get(`${base}/ticket-fields`)])
      statuses = res.ok ? res.data.statuses : []
      fields = fres.ok ? fres.data.fields : []
      columns = []
      import('../parts/TicketFilters.svelte').then((m) => (Filters = m.default))
      import('../parts/TicketTable.svelte').then((m) => (Table = m.default))
    }
    status = 'ready'
  }

  async function loadList(key, f) {
    const mine = ++ticking
    listStatus = 'loading'
    const res = await api.get(`/api/spaces/${encodeURIComponent(key)}/tickets${apiQuery(f)}`)
    if (mine !== ticking) return
    if (res.ok) {
      rows = res.data.tickets
      nextCursor = res.data.next_cursor
      moreFailed = false
      listStatus = 'ready'
    } else {
      listMessage = res.status === 422 || res.status === 400 ? res.message : ''
      listStatus = 'error'
    }
  }

  async function loadMore() {
    moreBusy = true
    moreFailed = false
    const mine = ticking
    const res = await api.get(`/api/spaces/${enc}/tickets${apiQuery(filters, nextCursor)}`)
    moreBusy = false
    if (mine !== ticking) return
    if (res.ok) {
      rows = [...rows, ...res.data.tickets]
      nextCursor = res.data.next_cursor
    } else {
      moreFailed = true
    }
  }

  function openCreate() {
    if (!canEdit || !enabled) return
    createOpen = true
    if (!CreateDialog) import('../parts/CreateTicketDialog.svelte').then((m) => (CreateDialog = m.default))
  }

  const change = (next) => go(`${path}${searchFromFilters(next)}`, { replace: true })
  const clear = () => change({ category: 'open' })

  $effect(() => {
    loadBase(params.key)
  })

  $effect(() => watchCreateKey(openCreate))

  $effect(() => {
    if (status === 'ready' && enabled) loadList(params.key, filters)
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
<div class="space-shell">
  {#if status !== 'missing'}
    <SpaceTree key={params.key} {canEdit} />
  {/if}
  <main class="main">
    {#if status === 'loading'}
      <Loading variant="rows" label={t.loading} />
    {:else if status === 'missing'}
      <EmptyState title={sp.notFoundTitle} cause={sp.notFound} action={{ label: sp.home, href: '/' }} />
    {:else if status === 'error'}
      <ErrorState title={t.errorTitle} cause={t.error} action={{ label: t.retry, onclick: () => loadBase(params.key) }} />
    {:else}
      <TicketsNav spaceKey={params.key} current="list" />
      <div class="title-row">
        <h1 class="title">{t.heading}</h1>
        {#if enabled && canEdit}<Button variant="primary" onclick={openCreate}>{t.createTicket}</Button>{/if}
      </div>
      {#if !enabled}
        <EmptyState
          title={t.offTitle}
          cause={space.role === 'admin' ? t.offAdmin : t.offOther}
          action={space.role === 'admin' ? { label: t.openSettings, href: `/s/${enc}/settings/tickets` } : undefined}
        />
      {:else}
        {#if Filters}
          <Filters spaceKey={params.key} {filters} {statuses} {fields} {columns} oncolumns={(ids) => (columns = ids)} onchange={change} onclear={narrowed ? clear : undefined} />
        {/if}
        {#if listStatus === 'loading'}
          <Loading variant="rows" label={t.loading} />
        {:else if listStatus === 'error'}
          <ErrorState
            title={t.errorTitle}
            cause={listMessage ? t.filterError(listMessage) : t.error}
            action={listMessage ? { label: t.clearFilters, onclick: clear } : { label: t.retry, onclick: () => loadList(params.key, filters) }}
          />
        {:else if rows.length === 0}
          {#if narrowed}
            <EmptyState cause={t.filteredEmpty} action={{ label: t.clearFilters, onclick: clear }} />
          {:else}
            <EmptyState title={t.emptyTitle} cause={canEdit ? t.emptyEditor : t.emptyViewer} action={canEdit ? { label: t.createTicket, variant: 'primary', onclick: openCreate } : undefined} />
          {/if}
        {:else if Table}
          <Table {rows} sort={filters.sort ?? 'rank'} order={filters.order} onsort={(key) => change(nextSort(filters, key))} fields={fields.filter((f) => columns.includes(f.id))} />
          {#if moreFailed}<p class="more-error" role="alert">{t.moreFailed}</p>{/if}
          {#if nextCursor}
            <div class="more"><Button loading={moreBusy} onclick={loadMore}>{moreBusy ? t.loadingMore : t.loadMore}</Button></div>
          {/if}
        {/if}
      {/if}
    {/if}
  </main>
</div>

{#if CreateDialog && enabled}
  <CreateDialog bind:open={createOpen} spaceKey={params.key} {statuses} me={session.user?.username} oncreate={(body) => createTicket(params.key, body)} />
{/if}

<style>
  .space-shell {
    display: flex;
    min-height: calc(100vh - var(--header-h));
  }

  .main {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
    padding: var(--main-pad-top) var(--main-pad-x);
  }

  .title-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-3);
  }

  .title {
    margin: 0;
    font-size: var(--t-h2);
    line-height: var(--t-h2-lh);
    letter-spacing: var(--t-h2-ls);
    font-weight: 700;
  }

  .more {
    display: flex;
  }

  .more-error {
    margin: 0;
    font-size: var(--t-small);
    color: var(--del-ink);
  }

  @media (max-width: 1023px) {
    .space-shell {
      flex-direction: column;
    }
  }

  @media (max-width: 639px) {
    .main {
      padding-left: var(--main-pad-x-mobile);
      padding-right: var(--main-pad-x-mobile);
    }
  }
</style>
