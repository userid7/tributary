<script>
  import { route, matchRoute, go } from './app/router.svelte.js'
  import { session, loadSession } from './app/session.svelte.js'
  import { chunk as ct } from './app/strings/chunk.js'

  const auth = () => import('./screens/Auth.svelte')
  const routes = [
    { path: '/', load: () => import('./screens/Home.svelte') },
    { path: '/profile', load: () => import('./screens/Profile.svelte') },
    { path: '/profile/agents/connect', load: () => import('./screens/ConnectAgent.svelte') },
    { path: '/login', load: auth },
    { path: '/welcome/:token', load: auth }, // same chunk as Login: it opens Welcome by itself
    { path: '/s/:key', load: () => import('./screens/Space.svelte') },
    { path: '/s/:key/new', load: () => import('./screens/NewPage.svelte') },
    { path: '/s/:key/tickets/*', load: () => import('./screens/Tickets.svelte') },
    { path: '/s/:key/t/:number', load: () => import('./screens/Tickets.svelte') },
    { path: '/tickets', load: () => import('./screens/Tickets.svelte') },
    { path: '/s/:key/p/:page', load: () => import('./screens/Page.svelte') },
    { path: '/s/:key/p/:page/edit', load: () => import('./screens/EditPage.svelte') },
    { path: '/s/:key/p/:page/history', load: () => import('./screens/History.svelte') },
    { path: '/s/:key/p/:page/diff', load: () => import('./screens/Diff.svelte') },
    { path: '/admin/users', load: () => import('./screens/AdminUsers.svelte') },
    { path: '/admin/users/:username', load: () => import('./screens/AdminUserDetail.svelte') },
    { path: '/admin/groups', load: () => import('./screens/AdminGroups.svelte') },
    { path: '/admin/groups/:id', load: () => import('./screens/AdminGroupDetail.svelte') },
    { path: '/admin/spaces', load: () => import('./screens/AdminSpaces.svelte') },
    { path: '/admin/audit', load: () => import('./screens/AdminAudit.svelte') },
    { path: '/s/:key/settings', load: () => import('./screens/SpaceSettings.svelte') },
    { path: '/s/:key/settings/members', load: () => import('./screens/SpaceSettings.svelte') },
    { path: '/s/:key/settings/trash', load: () => import('./screens/SpaceSettings.svelte') },
    { path: '/s/:key/settings/audit', load: () => import('./screens/SpaceSettings.svelte') },
    { path: '/s/:key/settings/tickets', load: () => import('./screens/SpaceSettings.svelte') },
    { path: '/search', load: () => import('./screens/Search.svelte') },
    { path: '/inbox', load: () => import('./screens/Inbox.svelte') },
    { path: '/profile/notifications', load: () => import('./screens/NotificationSettings.svelte') },
    ...(import.meta.env.DEV ? [{ path: '/_showcase', load: () => import('./dev/Showcase.svelte') }] : []),
    { path: '/*', load: () => import('./screens/NotFound.svelte') }, // last: anything no other route matched
  ]

  const open = (path) => path === '/_showcase' || path === '/login' || path.startsWith('/welcome/')

  let match = $derived(matchRoute(routes, route.path))

  // Lazy routes (the main chunk stays under 25 KB gzipped): load the screen on first visit.
  let lazy = $state({ path: null, component: null })
  let failed = $state(null) // the path whose screen could not be loaded
  let warned = false
  $effect(() => {
    const entry = routes.find((r) => matchRoute([r], route.path))
    if (!entry) return
    const path = route.path
    entry.load().then(
      (m) => {
        if (route.path === path) lazy = { path, component: m.default }
      },
      () => {
        if (route.path !== path) return
        failed = path
        // The toast code is already loaded (ToastHost), so this import needs no network; the new build's files are gone.
        if (!warned)
          import('./ui/toast.svelte.js').then(({ pushToast }) => {
            warned = true
            pushToast({ message: ct.stale, action: { label: ct.reload, onclick: () => location.reload() } })
          })
      },
    )
  })

  // The tab title follows the route. Its code loads right after mount, so the main chunk stays small.
  import('./app/title.svelte.js').then((m) => m.watchTitle(), () => {})

  // Loaded right after mount: toasts only appear after something happens.
  let ToastHost = $state(null)
  import('./ui/ToastHost.svelte').then((m) => (ToastHost = m.default), () => {})

  // Temporary password: only Choose a new password (and Log out) until it is changed.
  let ChoosePassword = $state(null)
  let QuickSwitcher = $state(null)
  let switcherOpen = $state(false)
  $effect(() => {
    if (session.status === 'must_change' && !ChoosePassword)
      import('./screens/ChoosePassword.svelte').then((m) => (ChoosePassword = m.default), () => {})
    // The header's search, bell, Menu and skip link (the forced password change bar gets the last two).
    if ((session.status === 'in' || session.status === 'must_change') && !session.menu)
      import('./parts/headerLazy.js').then((m) => Object.assign(session, m), () => {})
  })

  $effect(() => {
    if (session.status !== 'in') return
    const onKey = (e) => {
      if ((e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey && e.key.toLowerCase() === 'k') {
        e.preventDefault()
        if (!switcherOpen && document.querySelector('[role="dialog"][aria-modal="true"]')) return
        switcherOpen = !switcherOpen
        if (switcherOpen && !QuickSwitcher)
          import('./parts/QuickSwitcher.svelte').then((m) => (QuickSwitcher = m.default), () => {})
      }
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  })

  loadSession()

  // Not logged in: send to Login and remember the page that was asked for.
  $effect(() => {
    if (session.status === 'out' && !open(route.path)) {
      const next = encodeURIComponent(location.pathname + location.search)
      go(`/login?next=${next}`, { replace: true })
    }
  })
</script>

{#if session.status === 'must_change'}
  {#if ChoosePassword}<ChoosePassword />{/if}
{:else if open(route.path) || session.status === 'in'}
  {#if match && lazy.path === route.path}
    {@const Component = lazy.component}
    <Component params={match.params} />
  {:else if failed === route.path}
    <main class="failed"><p>{ct.failed}</p></main>
  {/if}
{/if}

{#if ToastHost}<ToastHost />{/if}
{#if QuickSwitcher}<QuickSwitcher bind:open={switcherOpen} />{/if}

<style>
  .failed {
    padding: var(--s-6) var(--s-5);
  }
</style>
