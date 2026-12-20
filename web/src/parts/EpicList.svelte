<script>
  import TicketKey from './TicketKey.svelte'
  import TicketTypeIcon from './TicketTypeIcon.svelte'
  import StatusLozenge from './StatusLozenge.svelte'
  import EpicProgress from './EpicProgress.svelte'
  import { ticketPath } from '../app/tickets.js'
  import { epics as t } from '../app/strings/ticketEpics.js'

  // The epics of a space, one row each (DESIGN 5.25): key, title, status, how many tickets, and the
  // progress bar with its words. `progress` maps an epic key to { status, stats }; a row whose numbers
  // are still coming says so, and one that failed says so without hiding the others.
  let { epics, spaceKey, progress = {} } = $props()
</script>

<ul class="list" aria-label={t.listLabel}>
  {#each epics as e (e.id)}
    {@const p = progress[e.key] ?? { status: 'loading' }}
    <li class="row">
      <div class="line">
        <TicketTypeIcon type="epic" />
        <TicketKey ticketKey={e.key} href={ticketPath(spaceKey, e.number)} resolved={e.status.category === 'done'} />
        <a class="title" href={ticketPath(spaceKey, e.number)}>{e.title}</a>
        <StatusLozenge name={e.status.name} category={e.status.category} />
      </div>
      <div class="meter">
        <EpicProgress stats={p.stats} status={p.status} label={t.progressLabel(e.key)} />
        {#if p.status === 'ready'}<span class="count">{t.tickets(p.stats.total)}</span>{/if}
      </div>
    </li>
  {/each}
</ul>

<style>
  .list {
    margin: 0;
    padding: 0;
    list-style: none;
    border: 1px solid var(--line);
    border-radius: var(--r-2);
  }

  .row {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
    padding: var(--s-3);
  }

  .row + .row {
    border-top: 1px solid var(--line);
  }

  .line {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-2);
    font-size: var(--t-ui);
  }

  .title {
    flex: 1;
    min-width: 12rem;
    color: var(--ink);
    font-weight: 600;
    text-decoration: none;
    overflow-wrap: anywhere;
  }

  .title:hover {
    color: var(--action);
    text-decoration: underline;
  }

  .title:focus-visible {
    outline: 2px solid var(--action);
    outline-offset: 2px;
  }

  .meter {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    justify-content: space-between;
    gap: var(--s-3);
    max-width: var(--content-max);
  }

  .meter > :global(:first-child) {
    flex: 1;
    min-width: 12rem;
  }

  .count {
    font-size: var(--t-small);
    color: var(--ink-muted);
    white-space: nowrap;
  }
</style>
