<script>
  import TicketKey from './TicketKey.svelte'
  import TicketTypeIcon from './TicketTypeIcon.svelte'
  import StatusLozenge from './StatusLozenge.svelte'
  import EpicProgress from './EpicProgress.svelte'
  import Button from '../ui/Button.svelte'
  import { ticketPath } from '../app/tickets.js'
  import { progress } from '../app/ticketLookups.js'
  import { epics as e, children as t } from '../app/strings/ticketEpics.js'

  // "Tickets in this epic" on an epic's ticket view: the progress, then a row per ticket.
  // `status` is loading, ready or error; `rows` are list rows; `onretry` reloads after an error.
  let { spaceKey, epicKey, rows = [], status = 'ready', onretry = undefined } = $props()
</script>

<section class="children" aria-labelledby="epic-children-heading">
  <h2 id="epic-children-heading" class="heading">{t.heading}</h2>
  {#if status === 'loading'}
    <p class="msg" role="status">{t.loading}</p>
  {:else if status === 'error'}
    <p class="msg error" role="alert">{t.error}</p>
    {#if onretry}<div><Button size="mini" onclick={onretry}>{e.retry}</Button></div>{/if}
  {:else}
    <EpicProgress stats={progress(rows)} label={e.progressLabel(epicKey)} />
    {#if rows.length}
      <ul class="list">
        {#each rows as r (r.id)}
          <li class="row">
            <TicketTypeIcon type={r.type} />
            <TicketKey ticketKey={r.key} href={ticketPath(spaceKey, r.number)} resolved={r.status.category === 'done'} />
            <a class="title" href={ticketPath(spaceKey, r.number)}>{r.title}</a>
            <StatusLozenge name={r.status.name} category={r.status.category} />
          </li>
        {/each}
      </ul>
    {/if}
  {/if}
</section>

<style>
  .children {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
  }

  .heading {
    margin: 0;
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    font-weight: 600;
    color: var(--ink-muted);
  }

  .msg {
    margin: 0;
    font-size: var(--t-ui);
    color: var(--ink-muted);
  }

  .msg.error {
    color: var(--del-ink);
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

  .title:focus-visible {
    outline: 2px solid var(--action);
    outline-offset: 2px;
  }
</style>
