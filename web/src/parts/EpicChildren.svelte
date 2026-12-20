<script>
  import EpicTickets from './EpicTickets.svelte'
  import { fetchChildren } from '../app/ticketLookups.js'

  // Loads the tickets of an epic (the list filtered by it) and again when the epic changes.
  let { spaceKey, epicKey } = $props()

  let status = $state('loading')
  let rows = $state([])
  let ticking = 0

  async function load(key) {
    const mine = ++ticking
    status = 'loading'
    const res = await fetchChildren(spaceKey, key)
    if (mine !== ticking) return
    rows = res.rows
    status = res.ok ? 'ready' : 'error'
  }

  $effect(() => {
    load(epicKey)
  })
</script>

<EpicTickets {spaceKey} {epicKey} {rows} {status} onretry={() => load(epicKey)} />
