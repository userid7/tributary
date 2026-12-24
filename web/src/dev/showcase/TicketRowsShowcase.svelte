<script>
  import TicketTable from '../../parts/TicketTable.svelte'

  // Sample content for the Showcase only (polish round, tickets: the phone ticket list and the priority word).
  const now = Math.floor(Date.now() / 1000)
  const row = (n, over = {}) => ({
    id: 500 + n,
    key: `ENG-${n}`,
    number: n,
    space_key: 'eng',
    type: 'task',
    title: `Sample ticket ${n}`,
    status: { id: 1, name: 'To do', category: 'todo' },
    assignee: null,
    priority: 'medium',
    points: 3,
    updated_at: now - 600,
    fields: [],
    ...over,
  })
  const rows = [
    row(21, { type: 'bug', title: 'Login fails on Safari 17 when the password manager fills the form first (sample)', priority: 'highest', status: { id: 2, name: 'In progress', category: 'in_progress' }, assignee: { username: 'rina', display_name: 'Rina Putri (sample)' } }),
    row(22, { type: 'story', title: 'Add export to CSV (sample)', priority: 'low' }),
    row(23, { title: 'A status with a very long custom name (sample)', priority: 'lowest', status: { id: 9, name: 'Waiting for the vendor reply', category: 'todo' }, assignee: { username: 'sam', display_name: 'Sam Lee (sample)' } }),
    row(24, { type: 'subtask', title: 'Done and unassigned (sample)', priority: 'high', status: { id: 4, name: 'Done', category: 'done' } }),
  ]
</script>

<section class="panel">
  <h2>Ticket list on a phone: one compact row per ticket (DESIGN 5.25)</h2>
  <p class="note">
    Under 800 px each ticket is one row: type icon and key, the title (two lines at most), the status, the priority with its word, and the person. The whole row is the link. Points and Updated stay on the ticket. Sample content.
  </p>

  <div class="group">
    <h3>Rows in a 360 px frame: long title, long status, unassigned, done</h3>
    <div class="phone"><TicketTable {rows} compact /></div>
  </div>

  <div class="group">
    <h3>The same rows as the desktop table: the priority word sits next to its glyph</h3>
    <TicketTable {rows} compact={false} />
  </div>
</section>

<style>
  .group {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
  }

  .phone {
    width: var(--phone-frame-w);
    max-width: 100%;
  }

  .panel {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
    padding: var(--s-5) 0;
    border-top: 1px solid var(--line);
  }

  h2,
  h3 {
    margin: 0;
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
</style>
