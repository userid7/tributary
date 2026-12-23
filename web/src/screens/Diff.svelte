<script>
  import { setDetail } from '../app/titleDetail.svelte.js'
  import Header from '../parts/Header.svelte'
  import Breadcrumbs from '../parts/Breadcrumbs.svelte'
  import EmptyState from '../ui/EmptyState.svelte'
  import ErrorState from '../ui/ErrorState.svelte'
  import Button from '../ui/Button.svelte'
  import Loading from '../ui/Loading.svelte'
  import { pushToast } from '../ui/toast.svelte.js'
  import { api } from '../app/api.js'
  import { go } from '../app/router.svelte.js'
  import { session, logOut } from '../app/session.svelte.js'
  import { toggleTheme, theme } from '../app/theme.svelte.js'
  import { bar } from '../app/strings/bar.js'
  import { space as sp } from '../app/strings/spaces.js'
  import { history as ht, diffScreen as t, restore as rt } from '../app/strings/history.js'

  // Fetched alongside the diff request so the screen stays under the 35 KB first-load budget.
  const panelPromise = import('../parts/DiffPanel.svelte')

  let { params } = $props()

  let status = $state('loading')
  let page = $state(null)
  let diffData = $state(null)
  let view = $state('inline')
  let badVersion = $state(false)
  let seq = 0

  let id = $derived(Number.parseInt(params.page, 10))
  let base = $derived(`/s/${encodeURIComponent(params.key)}`)
  let pageHref = $derived(page ? `${base}/p/${page.id}-${page.slug}` : base)
  let historyHref = $derived(`${pageHref}/history`)
  let canEdit = $derived(page?.role === 'admin' || page?.role === 'editor')
  let crumbs = $derived(
    page
      ? [
          { label: page.space_key, href: base },
          ...page.breadcrumbs.map((b) => ({ label: b.title, href: `${base}/p/${b.id}-${b.slug}` })),
          { label: page.title, href: pageHref },
          { label: t.backToHistory, href: historyHref },
          { label: t.breadcrumb },
        ]
      : [],
  )
  let versionOptions = $derived.by(() => {
    const max = Math.max(page?.version ?? 0, diffData?.to?.version ?? 0, diffData?.from?.version ?? 0)
    return Array.from({ length: max }, (_, i) => {
      const v = max - i
      return { value: String(v), label: t.versionOption(v) }
    })
  })
  let fromOptions = $derived(
    diffData && diffData.from === null
      ? [{ value: '0', label: t.beforeFirst }, ...versionOptions]
      : versionOptions,
  )
  let fromValue = $derived(diffData ? (diffData.from ? String(diffData.from.version) : '0') : '')
  let toValue = $derived(diffData ? String(diffData.to.version) : '')

  function diffApiQuery(from, to) {
    const qs = new URLSearchParams()
    if (from) qs.set('from', from)
    if (to) qs.set('to', to)
    const s = qs.toString()
    return s ? `?${s}` : ''
  }

  async function load(key, pageId, searchStr = location.search) {
    if (!Number.isInteger(pageId)) {
      status = 'missing'
      return
    }
    const callId = ++seq
    status = 'loading'
    badVersion = false
    const search = new URLSearchParams(searchStr)
    const fromParam = search.get('from') ?? ''
    const toParam = search.get('to') ?? ''
    const encKey = encodeURIComponent(key)
    const [pageRes, diffRes] = await Promise.all([
      api.get(`/api/spaces/${encKey}/pages/${pageId}`),
      api.get(`/api/spaces/${encKey}/pages/${pageId}/diff${diffApiQuery(fromParam, toParam)}`),
    ])
    if (callId !== seq) return
    if (pageRes.ok && diffRes.ok) {
      page = pageRes.data.page
      diffData = diffRes.data
      status = 'ready'
      const current = `${pageId}-${page.slug}`
      if (params.page !== current) go(`${base}/p/${current}/diff${searchStr}`, { replace: true })
    } else if (pageRes.status === 404 || diffRes.status === 404) {
      status = 'missing'
    } else if (diffRes.status === 422) {
      badVersion = true
      status = 'error'
    } else {
      status = 'error'
    }
  }

  async function selectVersions(nextFrom, nextTo) {
    const qs = new URLSearchParams()
    if (nextFrom && nextFrom !== '0') qs.set('from', nextFrom)
    if (nextTo) qs.set('to', nextTo)
    const search = `?${qs.toString()}`
    go(`${pageHref}/diff${search}`)
    const callId = ++seq
    const res = await api.get(
      `/api/spaces/${encodeURIComponent(params.key)}/pages/${id}/diff${search}`,
    )
    if (callId !== seq) return
    if (res.ok) {
      diffData = res.data
    } else if (res.status === 404) {
      status = 'missing'
    } else {
      badVersion = res.status === 422
      status = 'error'
    }
  }

  async function restoreVersion(version) {
    const res = await api.post(
      `/api/spaces/${encodeURIComponent(params.key)}/pages/${id}/versions/${version}/restore`,
    )
    if (res.ok) {
      pushToast({ message: rt.done(version, res.data.page.version) })
      go(pageHref)
    }
    return res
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
<main class="main">
  {#if status === 'loading'}
    <Loading variant="rows" label={t.loading} />
  {:else if status === 'missing'}
    <EmptyState title={ht.notFoundTitle} cause={ht.notFound} action={{ label: ht.backToSpace, href: base }} />
  {:else if status === 'error'}
    <ErrorState
      title={t.errorTitle}
      cause={badVersion ? t.invalidVersion : t.error}
      action={badVersion
        ? { label: t.backToHistory, href: historyHref }
        : { label: t.retry, onclick: () => load(params.key, id) }}
    />
  {:else}
    <section class="diff-screen">
      <Breadcrumbs items={crumbs} label={ht.breadcrumbs} />
      <div class="title-row">
        <h1 class="title">{t.heading(page.title)}</h1>
        <div class="title-actions">
          <Button variant="ghost" href={historyHref}>{t.backToHistory}</Button>
          <Button variant="ghost" href={pageHref}>{t.backToPage}</Button>
        </div>
      </div>

      {#await panelPromise}
        <Loading variant="rows" label={t.loading} />
      {:then { default: DiffPanel }}
        <DiffPanel
          {diffData}
          {fromOptions}
          toOptions={versionOptions}
          {fromValue}
          {toValue}
          bind:view
          onselect={selectVersions}
          onrestore={canEdit ? restoreVersion : undefined}
        />
      {:catch}
        <ErrorState title={t.errorTitle} cause={t.error} />
      {/await}
    </section>
  {/if}
</main>

<style>
  .main {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
    padding: var(--main-pad-top) var(--main-pad-x);
  }

  .diff-screen {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
    max-width: var(--content-max);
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

  .title {
    margin: 0;
    font-size: var(--t-h2);
    line-height: var(--t-h2-lh);
    letter-spacing: var(--t-h2-ls);
    font-weight: 700;
    overflow-wrap: anywhere;
  }

  @media (max-width: 639px) {
    .main {
      padding-left: var(--main-pad-x-mobile);
      padding-right: var(--main-pad-x-mobile);
    }
  }
</style>
