<script>
  import { route } from '../app/router.svelte.js'

  // One route entry for the ticket screens keeps App.svelte's route table (and every first
  // load) small: /tickets is My tickets, /s/:key/tickets the list, /s/:key/t/:number the ticket, /s/:key/tickets/epics the epics.
  let { params } = $props()

  const screens = {
    mine: () => import('./MyTickets.svelte'),
    list: () => import('./TicketList.svelte'),
    view: () => import('./Ticket.svelte'),
    epics: () => import('./Epics.svelte'),
  }
  let which = $derived(route.path === '/tickets' ? 'mine' : route.path.endsWith('/tickets') ? 'list' : route.path.endsWith('/tickets/epics') ? 'epics' : 'view')
  let Screen = $state(null)

  $effect(() => {
    const w = which
    Screen = null
    screens[w]().then((m) => {
      if (w === which) Screen = m.default
    })
  })
</script>

{#if Screen}<Screen {params} />{/if}
