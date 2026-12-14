<script>
  import { route, matchRoute, go } from './app/router.svelte.js'
  import { session, loadSession } from './app/session.svelte.js'
  import ToastHost from './ui/ToastHost.svelte'
  import Showcase from './dev/Showcase.svelte'
  import Login from './screens/Login.svelte'
  import Home from './screens/Home.svelte'
  import Profile from './screens/Profile.svelte'
  import ChoosePassword from './screens/ChoosePassword.svelte'

  const routes = [
    { path: '/', component: Home },
    { path: '/profile', component: Profile },
    { path: '/login', component: Login },
    ...(import.meta.env.DEV ? [{ path: '/_showcase', component: Showcase }] : []),
  ]

  const open = (path) => path === '/login' || path === '/_showcase'

  let match = $derived(matchRoute(routes, route.path))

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
  <ChoosePassword />
{:else if open(route.path) || session.status === 'in'}
  {#if match}
    {@const Component = match.component}
    <Component params={match.params} />
  {:else}
    <main class="not-found">
      <p>Page not found</p>
    </main>
  {/if}
{/if}

<ToastHost />

<style>
  .not-found {
    padding: var(--s-6) var(--s-5);
  }
</style>
