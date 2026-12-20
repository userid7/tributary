<script>
  import TicketCard from '../../parts/TicketCard.svelte'
  import BoardColumn from '../../parts/BoardColumn.svelte'
  import TicketsNav from '../../parts/TicketsNav.svelte'

  const statuses = [
    { id: 1, name: 'To do', category: 'todo' },
    { id: 2, name: 'In progress', category: 'in_progress' },
    { id: 4, name: 'Done', category: 'done' },
  ]
  const card = (n, over = {}) => ({
    id: n, key: `ENG-${n}`, number: n, space_key: 'eng', title: `Sample ticket ${n}`, type: 'task', status: statuses[0],
    assignee: null, priority: 'medium', labels: [], points: null, ...over,
  })
  const rina = { username: 'rina', display_name: 'Rina Putri (sample)' }
  const cards = {
    plain: card(40),
    full: card(42, { type: 'bug', priority: 'highest', assignee: rina, points: 3, labels: ['auth', 'web'], status: statuses[1] }),
    longTitle: card(43, { type: 'story', title: 'Sample ticket with a very long title that goes on and on so that it has to be cut after three lines and shows an ellipsis at the end of the third line, never more', assignee: rina, labels: ['a', 'b', 'c', 'd', 'e'] }),
    done: card(41, { status: statuses[2], points: 5.5, assignee: rina }),
  }

  // A live board: drag a card, or use its Move menu. Nothing is saved; this is the same parts and drag code the Board screen uses.
  let live = $state([card(1, { points: 2 }), card(2, { assignee: rina, points: 5 }), card(3, { status: statuses[1], priority: 'high' }), card(4, { status: statuses[2], points: 1 })])
  let draggingKey = $state(null)
  let target = $state(null)
  const place = (ticket, statusId, index) => {
    const rest = live.filter((x) => x.id !== ticket.id)
    const status = statuses.find((s) => s.id === statusId)
    const col = rest.filter((x) => x.status.id === statusId)
    const at = index === null || index >= col.length ? (col.length ? rest.indexOf(col.at(-1)) + 1 : rest.length) : rest.indexOf(col[index])
    live = [...rest.slice(0, at), { ...ticket, status }, ...rest.slice(at)]
  }
  const dnd = {
    enabled: true,
    onstart: (key) => (draggingKey = key),
    ontarget: (t) => (target = t),
    ondrop: (t) => place(live.find((x) => x.key === draggingKey), Number(t.container), t.index),
    onend: () => (draggingKey = null),
  }
  const onmove = (ticket, action, id) => {
    const col = live.filter((x) => x.status.id === ticket.status.id)
    const i = col.indexOf(ticket)
    if (action === 'status') place(ticket, id, null)
    else place(ticket, ticket.status.id, action === 'up' ? i - 1 : i + 1)
  }
</script>

<section class="panel">
  <h2>Board parts (DESIGN 5.25)</h2>
  <p class="note">Sample content. A card is one link; the Move menu appears on hover and focus (always on touch) and is the keyboard way to move it.</p>

  <div class="group">
    <h3>TicketsNav: Board current</h3>
    <TicketsNav spaceKey="eng" current="board" />
  </div>

  <div class="group">
    <h3>TicketCard: plain, full, long title with five labels, done with points (movable); a read-only card; the spot a picked-up card left</h3>
    <div class="cards">
      <TicketCard ticket={cards.plain} {statuses} canMove first last />
      <TicketCard ticket={cards.full} {statuses} canMove />
      <TicketCard ticket={cards.longTitle} {statuses} canMove />
      <TicketCard ticket={cards.done} {statuses} canMove last />
      <TicketCard ticket={cards.full} {statuses} />
      <TicketCard ticket={cards.plain} {statuses} dragging />
    </div>
  </div>

  <div class="group">
    <h3>BoardColumn: with cards and points, empty (dashed box), empty while something is dragged over it, with the drop line after the first card</h3>
    <div class="columns">
      <BoardColumn status={statuses[1]} tickets={[cards.full, cards.plain]} {statuses} canMove />
      <BoardColumn status={statuses[0]} tickets={[]} {statuses} canMove />
      <BoardColumn status={statuses[0]} tickets={[]} {statuses} canMove dropIndex={0} />
      <BoardColumn status={statuses[1]} tickets={[cards.full, cards.plain]} {statuses} canMove dropIndex={1} />
    </div>
  </div>

  <div class="group">
    <h3>Live board: drag with mouse or touch, or open a card's Move menu (nothing is saved)</h3>
    <div class="columns">
      {#each statuses as s (s.id)}
        <BoardColumn
          status={s}
          tickets={live.filter((x) => x.status.id === s.id)}
          {statuses}
          canMove
          {dnd}
          {draggingKey}
          dropIndex={target && Number(target.container) === s.id ? target.index : null}
          {onmove}
        />
      {/each}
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

  .cards {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(var(--board-col-w), 1fr));
    gap: var(--s-3);
  }

  .columns {
    display: flex;
    gap: var(--s-3);
    overflow-x: auto;
  }
</style>
