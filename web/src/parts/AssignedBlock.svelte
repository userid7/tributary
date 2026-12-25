<script>
  import Avatar from '../ui/Avatar.svelte'
  import BlockedMark from './BlockedMark.svelte'
  import PriorityIcon from './PriorityIcon.svelte'
  import TicketTypeIcon from './TicketTypeIcon.svelte'
  import TicketKey from './TicketKey.svelte'
  import StatusLozenge from './StatusLozenge.svelte'
  import ErrorState from '../ui/ErrorState.svelte'
  import { ticketPath } from '../app/tickets.js'
  import { assigned as t, list } from '../app/strings/ticketList.js'

  // "Assigned to you" on Home (DESIGN 5.25, 6): up to five open tickets and a link to all of them.
  // Renders nothing when `status` is ready and `items` is empty; there is no loading line, so Home
  // never flashes a block for someone with no tickets.
  let { status, items = [], onretry = undefined } = $props()
</script>

{#if status === 'error'}
  <ErrorState title={t.errorTitle} cause={t.error} action={{ label: t.retry, onclick: onretry }} />
{:else if status === 'ready' && items.length > 0}
  <section class="block" aria-labelledby="assigned-heading">
    <div class="top">
      <h2 id="assigned-heading" class="heading">{t.heading}</h2>
      <a class="all" href="/tickets">{t.viewAll}</a>
    </div>
    <ul class="list" aria-label={t.listLabel}>
      {#each items as r (r.id)}
        <li class="row">
          <span class="head">
            <TicketTypeIcon type={r.type} />
            <TicketKey ticketKey={r.key} />
            {#if r.blocked_by?.length}<BlockedMark keys={r.blocked_by} />{/if}
          </span>
          <a class="title" href={ticketPath(r.space_key, r.number)}>{r.title}</a>
          <span class="status"><StatusLozenge name={r.status.name} category={r.status.category} /></span>
          <span class="meta">
            {#if r.priority && r.priority !== 'medium'}<PriorityIcon priority={r.priority} word />{/if}
            <span class="who">
              {#if r.assignee}
                <Avatar name={r.assignee.display_name} />
              {:else}
                <span class="nobody" role="img" aria-label={list.unassigned}></span>
              {/if}
            </span>
          </span>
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
    margin-bottom: var(--s-5);
  }

  .top {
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

  /* Desktop: one line. Under 800 px the two-line ticket row (DESIGN 7.1 P7, D6). The whole row is the link. */
  .row {
    position: relative;
    display: flex;
    align-items: center;
    gap: var(--s-2);
    min-height: var(--touch-target);
    padding: var(--s-2) var(--s-3);
    font-size: var(--t-ui);
  }

  .row:hover {
    background: var(--hover);
  }

  .row + .row {
    border-top: 1px solid var(--line);
  }

  .head,
  .meta {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    flex: none;
  }

  .title {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--ink);
    text-decoration: none;
  }

  .title::after {
    content: '';
    position: absolute;
    inset: 0;
  }

  .title:hover {
    color: var(--action);
    text-decoration: underline;
  }

  .title:focus-visible {
    outline: none;
  }

  .title:focus-visible::after {
    outline: 2px solid var(--action);
    outline-offset: -2px;
  }

  .meta {
    order: 1;
  }

  .status {
    flex: none;
    order: 2;
  }

  .who {
    display: none;
  }

  .nobody {
    display: inline-block;
    width: var(--avatar-sm);
    height: var(--avatar-sm);
  }

  @media (max-width: 799px) {
    .row {
      display: grid;
      grid-template-columns: minmax(0, 1fr) auto;
      grid-template-areas:
        'head status'
        'title meta';
      align-content: center;
      row-gap: var(--s-1);
      min-height: var(--row-phone-h);
    }

    .head {
      grid-area: head;
    }

    .status {
      grid-area: status;
      justify-self: end;
    }

    .title {
      grid-area: title;
      display: -webkit-box;
      -webkit-box-orient: vertical;
      -webkit-line-clamp: 2;
      line-clamp: 2;
      white-space: normal;
      overflow-wrap: anywhere;
    }

    .meta {
      grid-area: meta;
    }

    .who {
      display: inline-flex;
    }
  }
</style>
