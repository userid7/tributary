<script>
  import Header from '../parts/Header.svelte'
  import SpaceList from '../parts/SpaceList.svelte'
  import Button from '../ui/Button.svelte'
  import EmptyState from '../ui/EmptyState.svelte'
  import ErrorState from '../ui/ErrorState.svelte'
  import Loading from '../ui/Loading.svelte'
  import { api } from '../app/api.js'
  import { go } from '../app/router.svelte.js'
  import { session, logOut } from '../app/session.svelte.js'
  import { notices } from '../app/notifications.svelte.js'
  import { home as t } from '../app/strings/home.js'
  import { recent as rt } from '../app/strings/recent.js'
  import { toggleTheme, theme } from '../app/theme.svelte.js'
  import { bar } from '../app/strings/bar.js'

  // Started at once, alongside the recent-changes fetch; keeps Home's first load under budget (FRONTEND rule 11).
  const recentList = import('../parts/RecentChanges.svelte')

  let status = $state('loading')
  let spaces = $state([])
  let creating = $state(false)
  let recentStatus = $state('loading')
  let changes = $state([])
  let nextCursor = $state(null)
  let loadingMore = $state(false)
  let loadMoreError = $state(false)
  let isAdmin = $derived(session.user?.is_site_admin)

  // "Unread for you": fetched and imported only once the header's count is above 0 (DESIGN 5.24).
  let UnreadBlock = $state(null)
  let unreadStatus = $state('loading')
  let unreadItems = $state([])

  async function loadUnread() {
    unreadStatus = 'loading'
    const res = await api.get('/api/me/notifications?unread_only=true&limit=5')
    unreadItems = res.ok ? (res.data?.notifications ?? []) : []
    unreadStatus = res.ok ? 'ready' : 'error'
  }

  $effect(() => {
    if (notices.unread > 0 && !UnreadBlock) {
      import('../parts/UnreadBlock.svelte').then((m) => (UnreadBlock = m.default))
      loadUnread()
    }
  })

  // "Assigned to you": after Home has rendered, and it draws nothing when nothing is assigned.
  let Assigned = $state(null)
  $effect(() => {
    if (status === 'ready' && spaces.length && !Assigned) import('../parts/AssignedTickets.svelte').then((m) => (Assigned = m.default), () => {})
  })

  const openUnread = (n) => import('../app/inbox.js').then((m) => m.markRead([n.id]))

  async function loadRecent() {
    recentStatus = 'loading'
    loadMoreError = false
    const res = await api.get('/api/recent')
    if (res.ok) {
      changes = Array.isArray(res.data?.changes) ? res.data.changes : []
      nextCursor = res.data?.next_cursor ?? null
      recentStatus = 'ready'
    } else {
      recentStatus = 'error'
    }
  }

  async function loadMore() {
    if (!nextCursor || loadingMore) return
    loadingMore = true
    loadMoreError = false
    const res = await api.get(`/api/recent?cursor=${encodeURIComponent(nextCursor)}`)
    loadingMore = false
    if (res.ok) {
      const incoming = Array.isArray(res.data?.changes) ? res.data.changes : []
      changes = [...changes, ...incoming]
      nextCursor = res.data?.next_cursor ?? null
    } else {
      loadMoreError = true
    }
  }

  async function load() {
    status = 'loading'
    const res = await api.get('/api/spaces')
    if (res.ok) {
      spaces = res.data.spaces
      status = 'ready'
      if (spaces.length > 0) loadRecent()
    } else {
      status = 'error'
    }
  }

  async function createSpace(key, name) {
    const res = await api.post('/api/spaces', { key, name })
    if (res.ok) {
      creating = false
      go(`/s/${res.data.space.key}`)
    }
    return res
  }

  load()

  let emptyAction = $derived(
    isAdmin ? { label: t.emptyAdminAction, variant: 'primary', onclick: () => (creating = true) } : t.emptyMemberAction,
  )
</script>

<Header
  name={session.user?.display_name}
  profileHref="/profile"
  adminHref={isAdmin ? '/admin/users' : undefined}
  adminLabel={bar.admin}
  logoutLabel={t.logout}
  onlogout={logOut}
  ontheme={toggleTheme}
  themeLabel={theme.current === 'dark' ? bar.toLight : bar.toDark}
/>
<main class="main">
  {#if status === 'loading'}
    <div class="spaces-col">
      <div class="top">
        <h1 class="heading">{t.heading}</h1>
      </div>
      <Loading variant="rows" label={t.loading} />
    </div>
  {:else if status === 'error'}
    <div class="spaces-col">
      <div class="top">
        <h1 class="heading">{t.heading}</h1>
      </div>
      <ErrorState title={t.errorTitle} cause={t.error} action={{ label: t.retry, onclick: load }} />
    </div>
  {:else if spaces.length === 0}
    <div class="spaces-col">
      <div class="top">
        <h1 class="heading">{t.heading}</h1>
      </div>
      <EmptyState
        title={t.emptyTitle}
        cause={isAdmin ? t.emptyAdmin : t.emptyMember}
        action={emptyAction}
      />
    </div>
  {:else}
    <div class="columns">
      {#if UnreadBlock && notices.unread > 0}
        <div class="unread-col">
          <UnreadBlock
            status={unreadStatus}
            items={unreadItems}
            count={notices.unread}
            onretry={loadUnread}
            onopen={openUnread}
          />
        </div>
      {/if}
      {#if Assigned}
        <div class="assigned-col"><Assigned /></div>
      {/if}
      <section class="spaces-col" aria-labelledby="spaces-heading">
        <div class="top">
          <h1 id="spaces-heading" class="heading">{t.heading}</h1>
          {#if isAdmin}
            <Button variant="secondary" onclick={() => (creating = true)}>{t.createSpace}</Button>
          {/if}
        </div>
        <SpaceList {spaces} label={t.heading} />
      </section>

      <section class="recent-col" aria-labelledby="recent-heading">
        <div class="top">
          <h2 id="recent-heading" class="heading">{rt.heading}</h2>
        </div>
        {#await recentList}
          <Loading variant="rows" label={rt.loading} />
        {:then { default: RecentChanges }}
          <RecentChanges
            {changes}
            showSpace={spaces.length > 1}
            status={recentStatus}
            hasMore={Boolean(nextCursor)}
            {loadingMore}
            {loadMoreError}
            onretry={loadRecent}
            onshowmore={loadMore}
          />
        {/await}
      </section>
    </div>
  {/if}
</main>

{#if isAdmin && creating}
  {#await import('../parts/CreateSpaceDialog.svelte') then { default: CreateSpaceDialog }}
    <CreateSpaceDialog bind:open={creating} oncreate={createSpace} />
  {/await}
{/if}

<style>
  .main {
    padding: var(--page-top) var(--page-x);
  }

  /* DESIGN 7.1 D6: what is about you on the left, your spaces on the right. */
  .columns {
    display: grid;
    grid-template-columns: minmax(0, var(--content-max)) var(--home-side-w);
    grid-template-rows: auto auto 1fr;
    grid-template-areas:
      'unread spaces'
      'assigned spaces'
      'recent spaces';
    column-gap: var(--column-gap);
    align-items: start;
  }

  .spaces-col {
    grid-area: spaces;
  }

  .unread-col {
    grid-area: unread;
  }

  .assigned-col {
    grid-area: assigned;
    min-width: 0;
  }

  .recent-col {
    grid-area: recent;
    max-width: var(--content-max);
  }

  /* On the block, not the column: an empty column adds no gap. */
  .unread-col > :global(*),
  .assigned-col > :global(*) {
    margin-bottom: var(--section-gap);
  }

  .top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-3);
    min-height: var(--btn-h);
    margin-bottom: var(--head-gap);
  }

  .heading {
    margin: 0;
    font-size: var(--t-h3);
    line-height: var(--t-h3-lh);
    letter-spacing: normal;
    font-weight: 600;
  }

  @media (max-width: 1023px) {
    .columns {
      grid-template-columns: minmax(0, 1fr);
      grid-template-rows: none;
      grid-template-areas:
        'unread'
        'assigned'
        'spaces'
        'recent';
    }

    .spaces-col {
      margin-bottom: var(--section-gap);
    }
  }
</style>
