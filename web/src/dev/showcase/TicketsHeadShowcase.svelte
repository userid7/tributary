<script>
  import TicketsHead from '../../parts/TicketsHead.svelte'
  import Button from '../../ui/Button.svelte'
</script>

<section class="panel">
  <h2>Tickets head (DESIGN 5.25)</h2>
  <p class="note">Breadcrumbs, heading with its actions, then the view tabs: the same order on List, Backlog, Epics and the Board. Sample content.</p>

  <div class="group">
    <h3>List, with an action</h3>
    <TicketsHead spaceKey="eng" current="list" heading="Tickets">
      <Button variant="primary">Create ticket</Button>
    </TicketsHead>
  </div>
  <div class="group">
    <h3>Backlog, two actions</h3>
    <TicketsHead spaceKey="eng" current="backlog" heading="Backlog">
      <div class="actions"><Button>Create sprint</Button><Button variant="primary">Create ticket</Button></div>
    </TicketsHead>
  </div>
  <div class="group">
    <h3>Epics, a viewer (no action)</h3>
    <TicketsHead spaceKey="eng" current="epics" heading="Epics" />
  </div>
</section>

<style>
  .panel {
    padding: var(--s-5) 0;
    border-top: 1px solid var(--line);
  }

  .note {
    color: var(--ink-muted);
    font-size: var(--t-ui);
  }

  .group {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
    margin-top: var(--s-5);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-2);
  }
</style>
