<script>
  import Tabs from '../ui/Tabs.svelte'
  import { nav as t } from '../app/strings/ticketNav.js'

  // The List / Board / Backlog / Epics tabs of the ticket screens (DESIGN 5.25, 4.7).
  let { spaceKey, current } = $props()

  let base = $derived(`/s/${encodeURIComponent(spaceKey)}/tickets`)
  let items = $derived([
    { id: 'list', label: t.list, href: base },
    { id: 'board', label: t.board, href: `${base}/board` },
    { id: 'backlog', label: t.backlog, href: `${base}/backlog` },
    { id: 'epics', label: t.epics, href: `${base}/epics` },
  ])
</script>

<Tabs {items} {current} label={t.label} />
