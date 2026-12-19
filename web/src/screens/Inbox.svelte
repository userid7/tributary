<script>
  import Header from '../parts/Header.svelte'
  import NotificationList from '../parts/NotificationList.svelte'
  import Button from '../ui/Button.svelte'
  import EmptyState from '../ui/EmptyState.svelte'
  import ErrorState from '../ui/ErrorState.svelte'
  import FormAlert from '../ui/FormAlert.svelte'
  import Loading from '../ui/Loading.svelte'
  import { pushToast } from '../ui/toast.svelte.js'
  import { api } from '../app/api.js'
  import { session, logOut } from '../app/session.svelte.js'
  import { notices } from '../app/notifications.svelte.js'
  import { groupByDay, markRead } from '../app/inbox.js'
  import { toggleTheme, theme } from '../app/theme.svelte.js'
  import { inbox as t } from '../app/strings/inbox.js'
  import { bar } from '../app/strings/bar.js'

  let status = $state('loading')
  let items = $state([])
  let nextCursor = $state(null)
  let loadingMore = $state(false)
  let moreError = $state(false)
  let marking = $state(false)
  let markError = $state(false)

  let groups = $derived(groupByDay(items))
  let hasUnread = $derived(notices.unread > 0 || items.some((n) => n.read_at == null))

  async function load() {
    status = 'loading'
    const res = await api.get('/api/me/notifications')
    if (res.ok) {
      items = res.data?.notifications ?? []
      nextCursor = res.data?.next_cursor ?? null
      status = 'ready'
    } else {
      status = 'error'
    }
  }

  async function loadMore() {
    if (!nextCursor || loadingMore) return
    loadingMore = true
    moreError = false
    const res = await api.get(`/api/me/notifications?cursor=${encodeURIComponent(nextCursor)}`)
    loadingMore = false
    if (res.ok) {
      items = [...items, ...(res.data?.notifications ?? [])]
      nextCursor = res.data?.next_cursor ?? null
    } else {
      moreError = true
    }
  }

  // Opening a row marks it read; the link itself navigates.
  function open(n) {
    if (n.read_at != null) return
    n.read_at = Math.floor(Date.now() / 1000)
    markRead([n.id])
  }

  async function markAll() {
    if (marking) return
    marking = true
    markError = false
    const res = await markRead('all')
    marking = false
    if (!res.ok) {
      markError = true
      return
    }
    const now = Math.floor(Date.now() / 1000)
    for (const n of items) n.read_at ??= now
    pushToast({ message: t.marked(res.data?.count ?? 0) })
  }

  load()
</script>

<Header
  name={session.user?.display_name}
  profileHref="/profile"
  adminHref={session.user?.is_site_admin ? '/admin/users' : undefined}
  adminLabel={bar.admin}
  logoutLabel={bar.logout}
  onlogout={logOut}
  ontheme={toggleTheme}
  themeLabel={theme.current === 'dark' ? bar.toLight : bar.toDark}
/>
<main class="main">
  <div class="column">
    <div class="top">
      <h1 class="heading">{t.heading}</h1>
      {#if status === 'ready' && items.length > 0}
        <Button variant="secondary" loading={marking} disabled={!hasUnread} onclick={markAll}>
          {marking ? t.marking : t.markAll}
        </Button>
      {/if}
    </div>
    <p class="intro">{t.intro}</p>
    {#if markError}<FormAlert title={t.markFailedTitle} message={t.markFailed} />{/if}

    {#if status === 'loading'}
      <Loading variant="rows" label={t.loading} />
    {:else if status === 'error'}
      <ErrorState title={t.errorTitle} cause={t.error} action={{ label: t.retry, onclick: load }} />
    {:else if items.length === 0}
      <EmptyState title={t.emptyTitle} cause={t.empty} />
    {:else}
      <NotificationList {groups} onopen={open} />
      {#if moreError}
        <ErrorState cause={t.olderError} action={{ label: t.retry, onclick: loadMore }} />
      {:else if nextCursor}
        <div><Button variant="secondary" loading={loadingMore} onclick={loadMore}>{loadingMore ? t.loadingOlder : t.showOlder}</Button></div>
      {:else}
        <p class="end">{t.end}</p>
      {/if}
    {/if}
  </div>
</main>

<style>
  .main {
    padding: var(--main-pad-top) var(--main-pad-x);
  }

  .column {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
    max-width: var(--content-max);
  }

  .top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-3);
    min-height: var(--btn-h);
  }

  .heading {
    margin: 0;
    font-size: var(--t-h3);
    line-height: var(--t-h3-lh);
    font-weight: 600;
  }

  .intro,
  .end {
    margin: 0;
    color: var(--ink-muted);
  }

  @media (max-width: 639px) {
    .main {
      padding-left: var(--main-pad-x-mobile);
      padding-right: var(--main-pad-x-mobile);
    }
  }
</style>
