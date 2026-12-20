<script>
  import AssignedBlock from './AssignedBlock.svelte'
  import { api } from '../app/api.js'

  // Loads the five newest open tickets assigned to you for Home. Imported after Home has rendered.
  let status = $state('loading')
  let items = $state([])

  async function load() {
    status = 'loading'
    const res = await api.get('/api/tickets/mine?category=open&limit=5')
    items = res.ok ? res.data.tickets : []
    status = res.ok ? 'ready' : 'error'
  }

  load()
</script>

<AssignedBlock {status} {items} onretry={load} />
