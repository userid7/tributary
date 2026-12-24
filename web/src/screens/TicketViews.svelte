<script>
  import TicketSpaceGate from '../parts/TicketSpaceGate.svelte'
  import { route } from '../app/router.svelte.js'

  // The board, backlog, sprint report and reports: /s/:key/tickets/board, /backlog, /sprints/:id and /reports. One screen
  // (every lazy chunk costs the shared first load a few bytes); the first load is only the gate, and the
  // three views are one chunk that opens once the space is known.
  let { params } = $props()

  const HEADINGS = { board: 'Board', backlog: 'Backlog', sprints: 'Sprint report', reports: 'Reports' }
  let which = $derived(route.path.split('/')[4])
  let sprintId = $derived(route.path.split('/')[5])
</script>

<TicketSpaceGate spaceKey={params.key} heading={HEADINGS[which] ?? HEADINGS.board} {sprintId} view={() => import('../parts/TicketViews.svelte')} />
