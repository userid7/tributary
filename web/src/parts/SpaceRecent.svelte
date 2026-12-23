<script>
  import { untrack } from 'svelte'
  import RecentChanges from './RecentChanges.svelte'
  import { api } from '../app/api.js'

  // The newest changes of one space for its home (DESIGN 5.22). Loaded with import() by SpaceHome so the
  // Space first load stays small. `load` is replaceable for the Showcase.
  let { spaceKey, load = (key) => api.get(`/api/recent?space=${encodeURIComponent(key)}&limit=10`) } = $props()

  let status = $state('loading') // loading, ready, error
  let changes = $state([])
  let ticking = 0 // the newest request; an older answer is dropped

  async function fetchChanges() {
    const mine = ++ticking
    status = 'loading'
    const res = await load(spaceKey)
    if (mine !== ticking) return
    changes = res.ok && Array.isArray(res.data?.changes) ? res.data.changes : []
    status = res.ok ? 'ready' : 'error'
  }

  $effect(() => {
    spaceKey
    untrack(fetchChanges)
  })
</script>

<RecentChanges {changes} {status} showSpace={false} emptyAction={null} onretry={fetchChanges} />
