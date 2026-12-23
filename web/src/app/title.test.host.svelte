<script>
  import { route } from './router.svelte.js'
  import { applyTitle } from './title.svelte.js'

  // Test host: what App.svelte does with the route, without mounting any screen.
  let { status = 'in' } = $props()
  $effect(() => applyTitle(route.path, status))
</script>
