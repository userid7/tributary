<script>
  import { route, matchRoute } from './router.svelte.js'

  let { routes = [] } = $props()
  let match = $derived(matchRoute(routes, route.path))
</script>

{#if match}
  {@const Component = match.component}
  <Component params={match.params} />
{:else}
  <p>Page not found</p>
{/if}
