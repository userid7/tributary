<script>
  import Avatar from '../ui/Avatar.svelte'
  import Menu from '../ui/Menu.svelte'
  import MenuItem from '../ui/MenuItem.svelte'
  import TicketKey from './TicketKey.svelte'
  import TicketTypeIcon from './TicketTypeIcon.svelte'
  import StatusLozenge from './StatusLozenge.svelte'
  import BlockedMark from './BlockedMark.svelte'
  import PriorityIcon from './PriorityIcon.svelte'
  import { drag } from '../app/dnd.js'
  import { ticketPath } from '../app/tickets.js'
  import { narrow } from '../app/viewport.svelte.js'
  import { backlog as t } from '../app/strings/backlog.js'

  // A backlog row (DESIGN 5.25): grip, type, key, title, up to two labels and "+N", the status lozenge,
  // the points chip and the assignee. `dnd` is the options of the `drag` action (leave it out for a
  // read-only row); `targets` ([{ id, label }]) are the places the "Move to" menu offers, and
  // `onmove(id)` reports the choice. `dragging` marks the spot a picked-up row came from. Under 800 px the row
  // is the two-line ticket row (DESIGN 7.1 P7, P8): no labels or grip, and Move to is a "⋯" button.
  let { ticket, targets = [], canMove = false, dragging = false, dnd = undefined, onmove = undefined } = $props()

  let open = $state(false)
  let el = $state(null)
  $effect(() => (el ? drag(el, () => dnd) : undefined))
  let labels = $derived(ticket.labels ?? [])
</script>

<div class="row" data-item={ticket.key} data-dragging={dragging ? 'true' : undefined} data-menu={open ? 'open' : undefined} bind:this={el}>
  {#if canMove}<span class="grip" aria-hidden="true" title={t.grip}>⋮⋮</span>{/if}
  <span class="lead">
    <TicketTypeIcon type={ticket.type} />
    <TicketKey ticketKey={ticket.key} />
    {#if narrow.on && ticket.blocked_by?.length}<BlockedMark keys={ticket.blocked_by} />{/if}
  </span>
  <a class="title" href={ticketPath(ticket.space_key, ticket.number)} draggable="false">{ticket.title}</a>
  {#if labels.length}
    <span class="labels">
      {#each labels.slice(0, 2) as l (l)}<span class="label">{l}</span>{/each}
      {#if labels.length > 2}<span class="label">+{labels.length - 2}</span>{/if}
    </span>
  {/if}
  <span class="status"><StatusLozenge name={ticket.status.name} category={ticket.status.category} /></span>
  <span class="tail">
    {#if ticket.points != null}<span class="points" role="img" aria-label={`${ticket.points} points`}>{ticket.points}</span>{/if}
    {#if ticket.priority !== 'medium'}<PriorityIcon priority={ticket.priority} word />{/if}
    {#if ticket.assignee}<Avatar name={ticket.assignee.display_name} />{:else}<span class="nobody" role="img" aria-label={t.unassigned} title={t.unassigned}></span>{/if}
  </span>
  {#if canMove && targets.length}
    <div class={narrow.on ? 'move dots' : 'move'} role="group" aria-label={t.moveGroup(ticket.key)}>
      <Menu label={narrow.on ? t.moreFor(ticket.key) : t.moveMenu} variant="ghost" size="mini" align="end" bind:open>
        {#each targets as x (x.id)}<MenuItem onclick={() => onmove?.(x.id)}>{x.label}</MenuItem>{/each}
      </Menu>
    </div>
  {/if}
</div>

<style>
  .row {
    position: relative;
    display: flex;
    align-items: center;
    gap: var(--s-2);
    min-height: var(--backlog-row-h);
    padding: 0 var(--s-3);
    border-top: 1px solid var(--line);
    background: var(--surface);
    -webkit-touch-callout: none;
  }

  .row:hover {
    background: var(--hover);
  }

  .row[data-dragging='true'] {
    outline: 1px dashed var(--line-strong);
    outline-offset: -1px;
    background: transparent;
  }

  .row[data-dragging='true'] > * {
    visibility: hidden;
  }

  .grip {
    flex-shrink: 0;
    color: var(--ink-muted);
    font-size: var(--t-small);
    letter-spacing: -0.2em;
    cursor: grab;
    user-select: none;
    opacity: 0;
  }

  .row:hover .grip,
  .row:focus-within .grip {
    opacity: 1;
  }

  /* A touch drags the row itself, so the grip would say nothing (DESIGN 7.1 P8). */
  @media (hover: none) {
    .grip {
      display: none;
    }
  }

  .title {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    color: var(--ink);
    font-size: var(--t-ui);
    text-decoration: none;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .title:hover {
    color: var(--action);
    text-decoration: underline;
  }

  .title:focus-visible {
    outline: 2px solid var(--action);
    outline-offset: 2px;
  }

  .lead,
  .status,
  .labels,
  .tail {
    display: inline-flex;
    align-items: center;
    gap: var(--s-1);
    flex-shrink: 0;
  }

  .lead,
  .tail {
    gap: var(--s-2);
  }

  .label {
    padding: 0 var(--s-2);
    background: var(--sunken);
    color: var(--ink-muted);
    border-radius: var(--r-1);
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
  }

  .points {
    display: inline-flex;
    align-items: center;
    height: var(--points-h);
    padding: 0 var(--s-2);
    background: var(--sunken);
    border-radius: var(--r-1);
    font-family: var(--font-mono);
    font-size: var(--t-small);
  }

  /* Unassigned is an empty slot (DESIGN 7.1 S12). */
  .nobody {
    width: var(--avatar-sm);
    height: var(--avatar-sm);
  }

  .move {
    flex-shrink: 0;
    opacity: 0;
  }

  .row:hover .move,
  .row:focus-within .move,
  .row[data-menu='open'] .move {
    opacity: 1;
  }

  @media (hover: none) {
    .move {
      opacity: 1;
    }
  }

  @media (max-width: 799px) {
    .row {
      display: grid;
      grid-template-columns: minmax(0, 1fr) auto auto;
      grid-template-areas: 'lead status move' 'title tail tail';
      align-content: center;
      column-gap: var(--s-2);
      min-height: var(--row-phone-h);
      padding: var(--s-2) var(--s-3);
    }

    .grip,
    .labels {
      display: none;
    }

    .lead {
      grid-area: lead;
    }

    .status {
      grid-area: status;
      justify-self: end;
    }

    .tail {
      grid-area: tail;
      justify-self: end;
    }

    .title {
      grid-area: title;
      display: -webkit-box;
      -webkit-line-clamp: 2;
      line-clamp: 2;
      -webkit-box-orient: vertical;
      white-space: normal;
      overflow-wrap: anywhere;
    }

    /* The whole row is the link, as in the ticket list. */
    .title::after {
      content: '';
      position: absolute;
      inset: 0;
    }

    /* The 44 px button reaches into the row's padding, so it does not make the first line taller. */
    .move {
      grid-area: move;
      position: relative;
      z-index: 1;
      margin-block: calc(var(--s-3) * -1);
      opacity: 1;
    }
  }
</style>
