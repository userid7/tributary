<script>
  import TicketSpaceGate from '../parts/TicketSpaceGate.svelte'

  // /s/:key/tickets/board. The first load is only the gate; the board itself is BoardView.
  let { params } = $props()
</script>

<TicketSpaceGate spaceKey={params.key} heading="Board" view={() => import('../parts/BoardView.svelte')} />
