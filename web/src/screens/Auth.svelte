<script>
  import Login from './Login.svelte'

  // The two screens a signed-out person can open. A sign-in link (/welcome/:token) loads Welcome on top of this chunk.
  let { params } = $props()
</script>

{#if params.token}
  {#await import('./Welcome.svelte') then { default: Welcome }}
    <Welcome {params} />
  {/await}
{:else}
  <Login />
{/if}
