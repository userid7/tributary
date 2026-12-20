<script>
  import Avatar from '../ui/Avatar.svelte'
  import Menu from '../ui/Menu.svelte'
  import MenuItem from '../ui/MenuItem.svelte'
  import TicketKey from './TicketKey.svelte'
  import TicketTypeIcon from './TicketTypeIcon.svelte'
  import StatusLozenge from './StatusLozenge.svelte'
  import { drag } from '../app/dnd.js'
  import { ticketPath } from '../app/tickets.js'
  import { backlog as t } from '../app/strings/backlog.js'

  // A backlog row (DESIGN 5.25): grip, type, key, title, up to two labels and "+N", the status lozenge,
  // the points chip and the assignee. `dnd` is the options of the `drag` action (leave it out for a
  // read-only row); `targets` ([{ id, label }]) are the places the "Move to" menu offers, and
  // `onmove(id)` reports the choice. `dragging` marks the spot a picked-up row came from.
  let { ticket, targets = [], canMove = false, dragging = false, dnd = undefined, onmove = undefined } = $props()

  let open = $state(false)
  let el = $state(null)
  $effect(() => (el ? drag(el, () => dnd) : undefined))
  let labels = $derived(ticket.labels ?? [])
</script>

<div class="row" data-item={ticket.key} data-dragging={dragging ? 'true' : undefined} data-menu={open ? 'open' : undefined} bind:this={el}>
  {#if canMove}<span class="grip" aria-hidden="true" title={t.grip}>⋮⋮</span>{/if}
  <TicketTypeIcon type={ticket.type} />
  <TicketKey ticketKey={ticket.key} />
  <a class="title" href={ticketPath(ticket.space_key, ticket.number)} draggable="false">{ticket.title}</a>
  {#if labels.length}
    <span class="labels">
      {#each labels.slice(0, 2) as l (l)}<span class="label">{l}</span>{/each}
      {#if labels.length > 2}<span class="label">+{labels.length - 2}</span>{/if}
    </span>
  {/if}
  <span class="tail">
    <StatusLozenge name={ticket.status.name} category={ticket.status.category} />
    {#if ticket.points != null}<span class="points" role="img" aria-label={`${ticket.points} points`}>{ticket.points}</span>{/if}
    {#if ticket.assignee}<Avatar name={ticket.assignee.display_name} />{:else}<span class="nobody" role="img" aria-label={t.unassigned} title={t.unassigned}>?</span>{/if}
  </span>
  {#if canMove && targets.length}
    <div class="move" role="group" aria-label={t.moveGroup(ticket.key)}>
      <Menu label={t.moveMenu} variant="ghost" size="mini" align="end" bind:open>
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

  @media (hover: none) {
    .grip {
      opacity: 1;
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

  .labels,
  .tail {
    display: inline-flex;
    align-items: center;
    gap: var(--s-1);
    flex-shrink: 0;
  }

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

  .nobody {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: var(--avatar-sm);
    height: var(--avatar-sm);
    border: 1px dashed var(--line-strong);
    border-radius: var(--r-2);
    color: var(--ink-muted);
    font-size: var(--t-small);
    line-height: 1;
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

  @media (max-width: 639px) {
    .row {
      flex-wrap: wrap;
      padding: var(--s-2) var(--s-3);
    }

    .title {
      flex-basis: calc(100% - var(--s-8));
    }

    .tail {
      margin-left: auto;
    }

    .move {
      opacity: 1;
    }
  }
</style>
