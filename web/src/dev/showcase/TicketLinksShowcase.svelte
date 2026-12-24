<script>
  import TicketLinks from '../../parts/TicketLinks.svelte'
  import TicketLinkPicker from '../../parts/TicketLinkPicker.svelte'
  import BlockedMark from '../../parts/BlockedMark.svelte'
  import TicketCard from '../../parts/TicketCard.svelte'
  import TicketTable from '../../parts/TicketTable.svelte'

  // Sample content for the Showcase only: the Links section, the link picker and the Blocked marker (SPEC 17.6d, DESIGN 5.25).
  const todo = { id: 1, name: 'To do', category: 'todo' }
  const doing = { id: 2, name: 'In progress', category: 'in_progress' }
  const done = { id: 4, name: 'Done', category: 'done' }
  const other = (n, title, status, type = 'task') => ({ id: 700 + n, key: `ENG-${n}`, title, type, status })
  const link = (kind, direction, t) => ({ kind, direction, phrase: { blocks: direction === 'out' ? 'blocks' : 'is blocked by', relates: 'relates to', duplicates: direction === 'out' ? 'duplicates' : 'is duplicated by' }[kind], ticket: t })
  const links = [
    link('blocks', 'in', other(3, 'Rotate the signing key (sample)', doing)),
    link('blocks', 'in', other(9, 'Provision the staging database (sample)', todo, 'story')),
    link('blocks', 'out', other(12, 'Ship the release (sample)', todo)),
    link('relates', 'out', other(15, 'Login fails on Safari 17 (sample)', done, 'bug')),
    link('duplicates', 'in', other(18, 'Cannot sign in on iPhone (sample)', todo, 'bug')),
  ]
  const ticket = { key: 'ENG-7', number: 7 }

  const card = { id: 7, key: 'ENG-7', number: 7, space_key: 'eng', title: 'Deploy the new login (sample)', type: 'task', status: todo, assignee: null, priority: 'high', labels: ['auth'], points: 3, blocked_by: ['ENG-3', 'ENG-9'] }
  const now = Math.floor(Date.now() / 1000)
  const row = { ...card, updated_at: now - 600, fields: [] }
  const rows = [row, { ...row, id: 8, key: 'ENG-8', number: 8, title: 'Not blocked (sample)', blocked_by: [] }]
  const wait = () => Promise.resolve({ ok: true })
</script>

<section class="panel">
  <h2>Ticket links and the Blocked marker (DESIGN 5.25)</h2>
  <p class="note">
    The Links section groups links by what they say, each row the other ticket's type, key, title and status. Editors get Link ticket and Remove; viewers read only. Searching, no match and a failed link show while the picker is used. Sample content.
  </p>

  <div class="group">
    <h3>Editor: five links in four groups, with Remove and Link ticket</h3>
    <TicketLinks {links} spaceKey="eng" {ticket} canEdit />
  </div>

  <div class="group">
    <h3>Viewer: the same links, no buttons</h3>
    <TicketLinks {links} spaceKey="eng" {ticket} />
  </div>

  <div class="group">
    <h3>No links yet (editor)</h3>
    <TicketLinks links={[]} spaceKey="eng" {ticket} canEdit />
  </div>

  <div class="group">
    <h3>No links yet (viewer)</h3>
    <TicketLinks links={[]} spaceKey="eng" {ticket} />
  </div>

  <div class="group">
    <h3>The link picker, as Link ticket opens it</h3>
    <TicketLinkPicker spaceKey="eng" ticketKey="ENG-7" onpick={wait} onclose={() => {}} />
  </div>

  <div class="group">
    <h3>The Blocked marker: one blocker, two blockers</h3>
    <BlockedMark keys={['ENG-3']} />
    <BlockedMark keys={['ENG-3', 'ENG-9']} />
  </div>

  <div class="group">
    <h3>On a board card</h3>
    <div class="card"><TicketCard ticket={card} /></div>
  </div>

  <div class="group">
    <h3>In the list: the desktop table and the phone rows</h3>
    <TicketTable {rows} compact={false} />
    <div class="phone"><TicketTable {rows} compact /></div>
  </div>
</section>

<style>
  .group {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--s-2);
  }

  .group > :global(*) {
    align-self: stretch;
  }

  .card {
    width: var(--board-col-w);
    max-width: 100%;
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
