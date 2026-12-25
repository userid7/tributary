<script>
  import TicketKey from './TicketKey.svelte'
  import TicketTypeIcon from './TicketTypeIcon.svelte'
  import StatusLozenge from './StatusLozenge.svelte'
  import EpicProgress from './EpicProgress.svelte'
  import { ticketPath } from '../app/tickets.js'
  import { epics as t } from '../app/strings/ticketEpics.js'

  // The epics of a space, one row each (DESIGN 5.25): key, title, status, how many tickets, and the
  // progress bar with its words. `epics` are list rows; each carries `progress` ({ done, total, done_points, total_points }).
  let { epics, spaceKey } = $props()
  const stats = (p) => ({ total: p.total, done: p.done, points: p.total_points, donePoints: p.done_points })
</script>

<ul class="list" aria-label={t.listLabel}>
  {#each epics as e (e.id)}
    {@const p = stats(e.progress)}
    <li class="row">
      <div class="line">
        <TicketTypeIcon type="epic" />
        <TicketKey ticketKey={e.key} href={ticketPath(spaceKey, e.number)} resolved={e.status.category === 'done'} />
        <a class="title" href={ticketPath(spaceKey, e.number)}>{e.title}</a>
        <StatusLozenge name={e.status.name} category={e.status.category} />
      </div>
      <div class="meter">
        <EpicProgress stats={p} label={t.progressLabel(e.key)} />
        <span class="count">{t.tickets(p.total)}</span>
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
    padding: var(--panel-pad);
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
