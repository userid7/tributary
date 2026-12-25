<script>
  import TicketCard from './TicketCard.svelte'
  import QuickCreate from './QuickCreate.svelte'
  import { column as t } from '../app/strings/boardParts.js'

  // One board column (DESIGN 5.25): the status name, the ticket count, the points shown, then the
  // cards in rank order. The whole column is a drop target (`data-drop` = the status id); `dropIndex`
  // draws the insertion line among the cards without the one being dragged. `statuses` feed the
  // cards' Move menus; `phoneHidden` hides the column under 640 px, where one column shows at a time; `onmove(ticket, action, statusId)` is a card menu choice.
  // Editors get the Create ticket row at the bottom when `onquick({ title, type })` is given (it answers { ok, message? }).
  let { status, tickets = [], statuses = [], canMove = false, dnd = undefined, draggingKey = null, dropIndex = null, phoneHidden = false, onmove = undefined, onquick = undefined } = $props()

  let points = $derived(tickets.reduce((n, x) => n + (x.points ?? 0), 0))
  let shown = $derived(tickets.filter((x) => x.key !== draggingKey).length)
  // Each card with the line that goes above it: the count of cards above it that are not being dragged.
  let rows = $derived.by(() => {
    let above = 0
    return tickets.map((ticket) => {
      const row = { ticket, line: dropIndex !== null && ticket.key !== draggingKey && above === dropIndex }
      if (ticket.key !== draggingKey) above++
      return row
    })
  })
</script>

<section class="column" data-drop={status.id} data-over={dropIndex !== null ? 'true' : undefined} data-phone-hidden={phoneHidden ? 'true' : undefined} aria-label={status.name}>
  <header class="head">
    <h2 class="name">{status.name}</h2>
    <span class="count" aria-label={t.count(tickets.length)}>{tickets.length}</span>
    {#if points > 0}<span class="points">{t.points(Math.round(points * 10) / 10)}</span>{/if}
  </header>
  {#if tickets.length === 0}
    <p class="empty" data-over={dropIndex !== null ? 'true' : undefined}>{t.empty}</p>
  {:else}
    <ul class="cards">
      {#each rows as r, i (r.ticket.id)}
        {#if r.line}<li class="line" aria-hidden="true"></li>{/if}
        <li>
          <TicketCard
            ticket={r.ticket}
            {statuses}
            {canMove}
            {dnd}
            dragging={r.ticket.key === draggingKey}
            first={i === 0}
            last={i === tickets.length - 1}
            onmove={(action, id) => onmove?.(r.ticket, action, id)}
          />
        </li>
      {/each}
      {#if dropIndex !== null && dropIndex >= shown}<li class="line" aria-hidden="true"></li>{/if}
    </ul>
  {/if}
  {#if canMove && onquick}<QuickCreate where={status.name} onsubmit={onquick} />{/if}
</section>

<style>
  .column {
    position: relative;
    flex: 1 0 var(--board-col-w);
    min-width: var(--board-col-w);
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
    padding: var(--s-2);
    background: var(--chrome);
    border: 1px solid var(--line);
    border-radius: var(--r-3);
  }

  .head {
    display: flex;
    align-items: baseline;
    gap: var(--s-2);
    padding: var(--s-1) var(--s-1) 0;
  }

  .name {
    margin: 0;
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    font-weight: 600;
  }

  .count {
    color: var(--ink-muted);
    font-size: var(--t-ui);
  }

  .points {
    margin-left: auto;
    color: var(--ink-muted);
    font-family: var(--font-mono);
    font-size: var(--t-small);
  }

  .cards {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
    margin: 0;
    padding: 0;
    list-style: none;
    flex: 1;
  }

  .line {
    height: 2px;
    margin: calc(var(--s-1) * -1) 0;
    background: var(--action);
    border-radius: var(--r-1);
  }

  .empty {
    display: flex;
    align-items: center;
    justify-content: center;
    min-height: var(--col-empty-h);
    margin: 0;
    border: 1px dashed var(--line);
    border-radius: var(--r-2);
    color: var(--ink-muted);
    font-size: var(--t-ui);
  }

  .empty[data-over='true'] {
    border-color: var(--action);
  }

  @media (max-width: 639px) {
    .column {
      flex-basis: 100%;
    }

    .column[data-phone-hidden='true'] {
      display: none;
    }

    /* The selected tab says the same (DESIGN 7.1 P9); screen readers keep the heading. */
    .head {
      position: absolute;
      width: 1px;
      height: 1px;
      overflow: hidden;
      clip-path: inset(50%);
    }
  }
</style>
