<script>
  import Tabs from '../ui/Tabs.svelte'
  import { nav as t } from '../app/strings/ticketNav.js'

  // The List / Board / Backlog / Epics / Reports tabs of the ticket screens (DESIGN 5.25, 4.7).
  let { spaceKey, current } = $props()

  let base = $derived(`/s/${encodeURIComponent(spaceKey)}/tickets`)
  let items = $derived(['list', 'board', 'backlog', 'epics', 'reports'].map((id) => ({ id, label: t[id], href: id === 'list' ? base : `${base}/${id}` })))
</script>

<Tabs {items} {current} label={t.label} />
