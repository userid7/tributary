<script>
  import Header from '../parts/Header.svelte'
  import TicketsNav from '../parts/TicketsNav.svelte'
  import SpaceTree from '../parts/SpaceTree.svelte'
  import EmptyState from '../ui/EmptyState.svelte'
  import ErrorState from '../ui/ErrorState.svelte'
  import Button from '../ui/Button.svelte'
  import Loading from '../ui/Loading.svelte'
  import { api } from '../app/api.js'
  import { session, logOut } from '../app/session.svelte.js'
  import { toggleTheme, theme } from '../app/theme.svelte.js'
  import { watchCreateKey, createTicket } from '../app/tickets.js'
  import { fetchEpics, fetchChildren, progress as sum } from '../app/ticketLookups.js'
  import { bar } from '../app/strings/bar.js'
  import { space as sp } from '../app/strings/spaces.js'
  import { list as lt } from '../app/strings/ticketList.js'
  import { epics as t } from '../app/strings/ticketEpics.js'

  // Every epic of the space with how far it is. There is no progress route, so each epic's tickets
  // are read from the list (`?epic=KEY`) a few at a time and summed here: done over all, by count and by points.
  let { params } = $props()

  let status = $state('loading') // loading, missing, error, ready
  let space = $state(null)
  let enabled = $state(false)
  let statuses = $state([])
  let epics = $state([])
  let progress = $state({})
  let List = $state(null)
  let CreateDialog = $state(null)
  let createOpen = $state(false)
  let ticking = 0

  let canEdit = $derived(space?.role === 'admin' || space?.role === 'editor')
  let enc = $derived(encodeURIComponent(params.key))

  async function loadProgress(key, list, mine) {
    for (let i = 0; i < list.length; i += 4) {
      await Promise.all(
        list.slice(i, i + 4).map(async (e) => {
          const res = await fetchChildren(key, e.key)
          if (mine === ticking) progress[e.key] = res.ok ? { status: 'ready', stats: sum(res.rows) } : { status: 'error' }
        }),
      )
    }
  }

  async function load(key) {
    const mine = ++ticking
    status = 'loading'
    progress = {}
    const base = `/api/spaces/${encodeURIComponent(key)}`
    const [sres, tres] = await Promise.all([api.get(base), api.get(`${base}/tickets/settings`)])
    if (mine !== ticking) return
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
      const [st, list] = await Promise.all([api.get(`${base}/ticket-statuses`), fetchEpics(key)])
      if (mine !== ticking) return
      statuses = st.ok ? st.data.statuses : []
      if (!list.ok) {
        status = 'error'
        return
      }
      epics = list.rows
      status = 'ready'
      import('../parts/EpicList.svelte').then((m) => (List = m.default))
      loadProgress(key, list.rows, mine)
      return
    }
    status = 'ready'
  }

  function openCreate() {
    if (!canEdit || !enabled) return
    createOpen = true
    if (!CreateDialog) import('../parts/CreateTicketDialog.svelte').then((m) => (CreateDialog = m.default))
  }

  $effect(() => {
    load(params.key)
  })

  $effect(() => watchCreateKey(openCreate))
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
      <ErrorState title={t.errorTitle} cause={t.error} action={{ label: t.retry, onclick: () => load(params.key) }} />
    {:else}
      <TicketsNav spaceKey={params.key} current="epics" />
      <div class="title-row">
        <h1 class="title">{t.heading}</h1>
        {#if enabled && canEdit}<Button variant="primary" onclick={openCreate}>{t.createEpic}</Button>{/if}
      </div>
      {#if !enabled}
        <EmptyState
          title={lt.offTitle}
          cause={space.role === 'admin' ? lt.offAdmin : lt.offOther}
          action={space.role === 'admin' ? { label: lt.openSettings, href: `/s/${enc}/settings/tickets` } : undefined}
        />
      {:else if epics.length === 0}
        <EmptyState title={t.emptyTitle} cause={canEdit ? t.emptyEditor : t.emptyViewer} action={canEdit ? { label: t.createEpic, variant: 'primary', onclick: openCreate } : undefined} />
      {:else if List}
        <List {epics} spaceKey={params.key} {progress} />
      {/if}
    {/if}
  </main>
</div>

{#if CreateDialog && enabled}
  <CreateDialog bind:open={createOpen} spaceKey={params.key} {statuses} me={session.user?.username} initialType="epic" oncreate={(body) => createTicket(params.key, body)} />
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
