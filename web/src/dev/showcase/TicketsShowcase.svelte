<script>
  import TicketKey from '../../parts/TicketKey.svelte'
  import StatusLozenge from '../../parts/StatusLozenge.svelte'
  import PriorityIcon from '../../parts/PriorityIcon.svelte'
  import TicketTypeIcon from '../../parts/TicketTypeIcon.svelte'
  import { typeOrder, priorityOrder } from '../../app/strings/tickets.js'
</script>

<section class="panel">
  <h2>Ticket primitives (DESIGN 5.25)</h2>
  <p class="note">Sample content. Icons stand alone with an accessible name; the lozenge follows the status category.</p>

  <div class="group">
    <h3>TicketKey: muted, strong, link, resolved link, missing</h3>
    <div class="row">
      <TicketKey ticketKey="ENG-42" />
      <TicketKey ticketKey="ENG-42" strong />
      <TicketKey ticketKey="ENG-42" href="/s/eng/t/42" />
      <TicketKey ticketKey="ENG-41" href="/s/eng/t/41" resolved />
      <TicketKey ticketKey="ENG-999" missing />
    </div>
  </div>

  <div class="group">
    <h3>StatusLozenge: To do, In progress, Done, long custom name</h3>
    <div class="row">
      <StatusLozenge name="To do" category="todo" />
      <StatusLozenge name="In progress" category="in_progress" />
      <StatusLozenge name="In review" category="in_progress" />
      <StatusLozenge name="Done" category="done" />
      <StatusLozenge name="Waiting for the vendor to answer" category="todo" />
    </div>
  </div>

  <div class="group">
    <h3>TicketTypeIcon: every type</h3>
    <div class="row">
      {#each typeOrder as type (type)}<TicketTypeIcon {type} />{/each}
    </div>
  </div>

  <div class="group">
    <h3>PriorityIcon: every priority</h3>
    <div class="row">
      {#each priorityOrder as priority (priority)}<PriorityIcon {priority} />{/each}
    </div>
  </div>
</section>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
    padding: var(--s-4);
    background: var(--chrome);
    border: 1px solid var(--line);
    border-radius: var(--r-2);
  }

  h2,
  h3 {
    margin: 0;
  }

  h2 {
    font-size: var(--t-h2);
    line-height: var(--t-h2-lh);
    font-weight: 600;
  }

  h3 {
    font-size: var(--t-small);
    color: var(--ink-muted);
  }

  .note {
    margin: 0;
    font-size: var(--t-small);
    color: var(--ink-muted);
  }

  .group {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
  }

  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-4);
  }
</style>
