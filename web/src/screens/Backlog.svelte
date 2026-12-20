<script>
  import TicketSpaceGate from '../parts/TicketSpaceGate.svelte'

  // /s/:key/tickets/backlog. The first load is only the gate; the backlog itself is BacklogView.
  let { params } = $props()
</script>

<TicketSpaceGate spaceKey={params.key} heading="Backlog" view={() => import('../parts/BacklogView.svelte')} />
