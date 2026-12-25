<script>
  import { setDetail } from '../app/titleDetail.svelte.js'
  import Header from '../parts/Header.svelte'
  import SpaceTree from '../parts/SpaceTree.svelte'
  import Breadcrumbs from '../parts/Breadcrumbs.svelte'
  import EmptyState from '../ui/EmptyState.svelte'
  import ErrorState from '../ui/ErrorState.svelte'
  import Button from '../ui/Button.svelte'
  import Loading from '../ui/Loading.svelte'
  import { api } from '../app/api.js'
  import { go } from '../app/router.svelte.js'
  import { session, logOut } from '../app/session.svelte.js'
  import { toggleTheme, theme } from '../app/theme.svelte.js'
  import { bar } from '../app/strings/bar.js'
  import { space as sp } from '../app/strings/spaces.js'
  import { history as t } from '../app/strings/history.js'

  // Fetched alongside the versions request so the screen stays under the 35 KB first-load budget.
  const timelinePromise = import('../parts/VersionTimeline.svelte')

  let { params } = $props()

  let status = $state('loading')
  let page = $state(null)
  let versions = $state([])
  let ticket = $state(null) // set when the page is a ticket
  let nextCursor = $state(null)
  let selected = $state([])
  let loadingMore = $state(false)
  let loadMoreError = $state(false)
  let seq = 0

  let id = $derived(Number.parseInt(params.page, 10))
  let base = $derived(`/s/${encodeURIComponent(params.key)}`)
  let canEdit = $derived(page?.role === 'admin' || page?.role === 'editor')
  let pageHref = $derived(page ? `${base}/p/${page.id}-${page.slug}` : base)
  let diffBase = $derived(`${pageHref}/diff`)
  // A ticket reads like the ticket screen (Tickets, then the key); a page shows its place in the tree.
  let trail = $derived(
    ticket
      ? [
          { label: t.tickets, href: `${base}/tickets` },
          { label: ticket.key, href: `${base}/t/${ticket.number}` },
        ]
      : page
        ? [...page.breadcrumbs.map((b) => ({ label: b.title, href: `${base}/p/${b.id}-${b.slug}` })), { label: page.title, href: pageHref }]
        : [],
  )
  let crumbs = $derived(page ? [{ label: page.space_key, space: true, href: base }, ...trail, { label: t.breadcrumb }] : [])
  let pair = $derived(
    selected.length === 2
      ? { from: Math.min(selected[0], selected[1]), to: Math.max(selected[0], selected[1]) }
      : null,
  )

  async function load(key, pageId) {
    if (!Number.isInteger(pageId)) {
      status = 'missing'
      return
    }
    const callId = ++seq
    status = 'loading'
    selected = []
    loadMoreError = false
    const encKey = encodeURIComponent(key)
    const [pageRes, verRes] = await Promise.all([
      api.get(`/api/spaces/${encKey}/pages/${pageId}`),
      api.get(`/api/spaces/${encKey}/pages/${pageId}/versions`),
    ])
    if (callId !== seq) return
    if (pageRes.ok && verRes.ok) {
      page = pageRes.data.page
      ticket = pageRes.data.ticket ?? null
      versions = verRes.data.versions
      nextCursor = verRes.data.next_cursor ?? null
      status = 'ready'
      const current = `${pageId}-${page.slug}`
      if (params.page !== current) go(`${base}/p/${current}/history`, { replace: true })
    } else if (pageRes.status === 404 || verRes.status === 404) {
      status = 'missing'
    } else {
      status = 'error'
    }
  }

  async function loadOlder() {
    if (!nextCursor || loadingMore) return
    loadingMore = true
    loadMoreError = false
    const res = await api.get(
      `/api/spaces/${encodeURIComponent(params.key)}/pages/${id}/versions?cursor=${encodeURIComponent(nextCursor)}`,
    )
    loadingMore = false
    if (res.ok) {
      versions = [...versions, ...res.data.versions]
      nextCursor = res.data.next_cursor ?? null
    } else {
      loadMoreError = true
    }
  }

  $effect(() => {
    load(params.key, id)
  })

  // The tab title names the page.
  $effect(() => {
    if (page) setDetail(page.title)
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
    <SpaceTree key={params.key} currentId={Number.isInteger(id) ? id : undefined} {canEdit} />
  {/if}
  <main class="main">
    {#if status === 'loading'}
      <Loading variant="rows" label={t.loading} />
    {:else if status === 'missing'}
      <EmptyState title={t.notFoundTitle} cause={t.notFound} action={{ label: t.backToSpace, href: base }} />
    {:else if status === 'error'}
      <ErrorState title={t.errorTitle} cause={t.error} action={{ label: t.retry, onclick: () => load(params.key, id) }} />
    {:else}
      <section class="history">
        <Breadcrumbs items={crumbs} label={t.breadcrumbs} />
        <div class="title-row">
          <h1 class="title">{t.heading(page.title)}</h1>
          <div class="title-actions">
            {#if versions.length > 1 || nextCursor}
              {#if pair}
                <Button variant="primary" href={`${diffBase}?from=${pair.from}&to=${pair.to}`}>
                  {t.compare(pair.from, pair.to)}
                </Button>
              {:else}
                <Button variant="secondary" disabled>{t.compareDisabled}</Button>
              {/if}
            {/if}
          </div>
        </div>

        {#if versions.length <= 1 && !nextCursor}
          <EmptyState title={t.emptyTitle} cause={t.empty} action={{ label: t.backToPage, href: pageHref }} />
        {:else}
          {#await timelinePromise}
            <Loading variant="rows" label={t.loading} />
          {:then { default: VersionTimeline }}
            <VersionTimeline
              {versions}
              {diffBase}
              bind:selected
              statusText={selected.length === 0
                ? t.selectionHint
                : selected.length === 1
                  ? t.oneSelected(selected[0])
                  : t.compare(pair.from, pair.to)}
              endText={!nextCursor && !loadMoreError ? t.endOfHistory : undefined}
            />
          {:catch}
            <ErrorState title={t.errorTitle} cause={t.error} />
          {/await}
          {#if loadMoreError}
            <ErrorState cause={t.loadOlderError} action={{ label: t.retry, onclick: loadOlder }} />
          {:else if nextCursor}
            <div class="more">
              <Button variant="secondary" loading={loadingMore} onclick={loadOlder}>
                {loadingMore ? t.loadingOlder : t.showOlder}
              </Button>
            </div>
          {/if}
        {/if}
      </section>
    {/if}
  </main>
</div>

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
    gap: var(--block-gap);
    padding: var(--page-top) var(--page-x);
  }

  .history {
    display: flex;
    flex-direction: column;
    gap: var(--block-gap);
    max-width: var(--content-max);
  }

  .history > :global(nav) {
    margin-bottom: calc(var(--group-gap) - var(--block-gap));
  }

  .title-row {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--s-3);
  }

  .title-actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-2);
  }

  .more {
    display: flex;
    justify-content: flex-start;
  }

  @media (max-width: 1023px) {
    .space-shell {
      flex-direction: column;
    }
  }
</style>
