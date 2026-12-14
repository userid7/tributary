<script>
  import { route, matchRoute } from './app/router.svelte.js'
  import ToastHost from './ui/ToastHost.svelte'
  import Showcase from './dev/Showcase.svelte'

  const routes = import.meta.env.DEV
    ? [{ path: '/_showcase', component: Showcase }]
    : []

  let match = $derived(matchRoute(routes, route.path))
</script>

{#if match}
  {@const Component = match.component}
  <Component params={match.params} />
{:else}
  <main class="not-found">
    <p>Page not found</p>
  </main>
{/if}

<ToastHost />

<style>
  .not-found {
    padding: var(--s-6) var(--s-5);
  }
</style>
