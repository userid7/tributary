<script>
  import TicketKey from './TicketKey.svelte'
  import StatusLozenge from './StatusLozenge.svelte'
  import ErrorState from '../ui/ErrorState.svelte'
  import { ticketPath } from '../app/tickets.js'
  import { assigned as t } from '../app/strings/ticketList.js'

  // "Assigned to you" on Home (DESIGN 5.25, 6): up to five open tickets and a link to all of them.
  // Renders nothing when `status` is ready and `items` is empty; there is no loading line, so Home
  // never flashes a block for someone with no tickets.
  let { status, items = [], onretry = undefined } = $props()
</script>

{#if status === 'error'}
  <ErrorState title={t.errorTitle} cause={t.error} action={{ label: t.retry, onclick: onretry }} />
{:else if status === 'ready' && items.length > 0}
  <section class="block" aria-labelledby="assigned-heading">
    <div class="head">
      <h2 id="assigned-heading" class="heading">{t.heading}</h2>
      <a class="all" href="/tickets">{t.viewAll}</a>
    </div>
    <ul class="list" aria-label={t.listLabel}>
      {#each items as r (r.id)}
        <li class="row">
          <TicketKey ticketKey={r.key} />
          <a class="title" href={ticketPath(r.space_key, r.number)}>{r.title}</a>
          <StatusLozenge name={r.status.name} category={r.status.category} />
        </li>
      {/each}
    </ul>
  </section>
{/if}

<style>
  .block {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
  }

  .head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: var(--s-3);
  }

  .heading {
    margin: 0;
    font-size: var(--t-h4);
    line-height: var(--t-h4-lh);
    font-weight: 600;
  }

  .all {
    color: var(--action);
    font-size: var(--t-ui);
  }

  .list {
    margin: 0;
    padding: 0;
    list-style: none;
    border: 1px solid var(--line);
    border-radius: var(--r-2);
  }

  .row {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    padding: var(--s-2) var(--s-3);
    font-size: var(--t-ui);
  }

  .row + .row {
    border-top: 1px solid var(--line);
  }

  .title {
    flex: 1;
    min-width: 0;
    color: var(--ink);
    text-decoration: none;
    overflow-wrap: anywhere;
  }

  .title:hover {
    color: var(--action);
    text-decoration: underline;
  }
</style>
