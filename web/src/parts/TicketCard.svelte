<script>
  import Avatar from '../ui/Avatar.svelte'
  import Menu from '../ui/Menu.svelte'
  import MenuItem from '../ui/MenuItem.svelte'
  import TicketKey from './TicketKey.svelte'
  import BlockedMark from './BlockedMark.svelte'
  import PriorityIcon from './PriorityIcon.svelte'
  import TicketTypeIcon from './TicketTypeIcon.svelte'
  import { drag } from '../app/dnd.js'
  import { ticketPath } from '../app/tickets.js'
  import { card as t } from '../app/strings/boardParts.js'

  // A board card (DESIGN 5.25): the whole card is one link to the ticket. `dnd` is the options of the
  // `drag` action (leave it out for a read-only card); `canMove` adds the keyboard way to move: a menu
  // with Move to <status>, Move up and Move down, which calls `onmove('status', id)`, `onmove('up')` or
  // `onmove('down')`. `dragging` marks the spot a picked-up card came from.
  let { ticket, statuses = [], first = false, last = false, canMove = false, dragging = false, dnd = undefined, onmove = undefined } = $props()

  let open = $state(false)
  let el = $state(null)
  $effect(() => (el ? drag(el, () => dnd) : undefined))
  let others = $derived(statuses.filter((s) => s.id !== ticket.status.id))
  let labels = $derived(ticket.labels ?? [])
</script>

<div class="card" data-item={ticket.key} data-dragging={dragging ? 'true' : undefined} data-menu={open ? 'open' : undefined} bind:this={el}>
  <a class="title" href={ticketPath(ticket.space_key, ticket.number)} draggable="false">{ticket.title}</a>
  {#if labels.length}
    <ul class="labels" aria-label={t.labels}>
      {#each labels.slice(0, 3) as l (l)}<li class="label">{l}</li>{/each}
      {#if labels.length > 3}<li class="label">{t.moreLabels(labels.length - 3)}</li>{/if}
    </ul>
  {/if}
  {#if ticket.blocked_by?.length}<BlockedMark keys={ticket.blocked_by} />{/if}
  <div class="meta">
    <TicketTypeIcon type={ticket.type} />
    <TicketKey ticketKey={ticket.key} />
    <PriorityIcon priority={ticket.priority} word />
    {#if ticket.points != null}<span class="points" role="img" aria-label={t.points(ticket.points)}>{ticket.points}</span>{/if}
    <span class="who">
      {#if ticket.assignee}
        <Avatar name={ticket.assignee.display_name} />
      {:else}
        <span class="nobody" role="img" aria-label={t.unassigned} title={t.unassigned}>?</span>
      {/if}
    </span>
    {#if canMove}
      <div class="move" role="group" aria-label={t.moveGroup(ticket.key)}>
        <Menu label={t.move} variant="ghost" size="mini" align="end" bind:open>
          {#each others as s (s.id)}<MenuItem onclick={() => onmove?.('status', s.id)}>{t.moveTo(s.name)}</MenuItem>{/each}
          <MenuItem disabled={first} onclick={() => onmove?.('up')}>{t.up}</MenuItem>
          <MenuItem disabled={last} onclick={() => onmove?.('down')}>{t.down}</MenuItem>
        </Menu>
      </div>
    {/if}
  </div>
</div>

<style>
  .card {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
    padding: var(--s-3);
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--r-2);
    -webkit-touch-callout: none;
  }

  .card:hover {
    border-color: var(--line-strong);
  }

  .card[data-dragging='true'] {
    border: 1px dashed var(--line-strong);
    background: transparent;
  }

  .card[data-dragging='true'] > * {
    visibility: hidden;
  }

  /* The link covers the card, so a click anywhere opens the ticket; the move menu sits above it. */
  .title {
    display: -webkit-box;
    -webkit-line-clamp: 3;
    line-clamp: 3;
    -webkit-box-orient: vertical;
    overflow: hidden;
    color: var(--ink);
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    text-decoration: none;
    overflow-wrap: anywhere;
  }

  .title::after {
    content: '';
    position: absolute;
    inset: 0;
    border-radius: var(--r-2);
  }

  .title:focus-visible::after {
    outline: 2px solid var(--action);
    outline-offset: 2px;
  }

  .labels {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-1);
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .label {
    padding: 0 var(--s-2);
    background: var(--sunken);
    color: var(--ink-muted);
    border-radius: var(--r-1);
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
  }

  /* The Move button is the last item of this row, so it can never sit on the title; the row wraps in a narrow column. */
  .meta {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-2);
  }

  .points {
    display: inline-flex;
    align-items: center;
    height: var(--points-h);
    padding: 0 var(--s-2);
    background: var(--sunken);
    color: var(--ink);
    border-radius: var(--r-1);
    font-family: var(--font-mono);
    font-size: var(--t-small);
  }

  .who {
    margin-left: auto;
    display: inline-flex;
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
    position: relative;
    z-index: 1;
    opacity: 0;
  }

  .card:hover .move,
  .card:focus-within .move,
  .card[data-menu='open'] .move {
    opacity: 1;
  }

  @media (hover: none) {
    .move {
      opacity: 1;
    }
  }

  @media (max-width: 639px) {
    .move {
      opacity: 1;
    }
  }
</style>
