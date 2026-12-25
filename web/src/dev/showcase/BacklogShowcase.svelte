<script>
  import BacklogRow from '../../parts/BacklogRow.svelte'
  import SprintBox from '../../parts/SprintBox.svelte'
  import InlineConfirm from '../../ui/InlineConfirm.svelte'
  import SprintDialog from '../../parts/SprintDialog.svelte'
  import Button from '../../ui/Button.svelte'

  const statuses = [
    { id: 1, name: 'To do', category: 'todo' },
    { id: 2, name: 'In progress', category: 'in_progress' },
    { id: 4, name: 'Done', category: 'done' },
  ]
  const rina = { username: 'rina', display_name: 'Rina Putri (sample)' }
  const row = (n, over = {}) => ({
    id: n, key: `ENG-${n}`, number: n, space_key: 'eng', title: `Sample ticket ${n}`, type: 'task', status: statuses[0],
    assignee: null, priority: 'medium', labels: [], points: null, sprint: null, ...over,
  })
  const targets = [{ id: '15', label: 'Move to Sprint 15' }, { id: 'backlog', label: 'Move to Backlog' }]
  const sprint = (over = {}) => ({ id: 14, name: 'Sprint 14', goal: '', starts_on: '2099-12-14', ends_on: '2099-12-25', state: 'active', ...over })
  const tickets = [
    row(42, { type: 'bug', status: statuses[1], assignee: rina, points: 3, labels: ['auth', 'web', 'urgent'] }),
    row(41, { type: 'story', status: statuses[2], points: 5.5, title: 'Sample ticket with a very long title that has to be cut with an ellipsis on one line so the row stays 36 px tall' }),
    row(40),
  ]
  const targetsFor = () => targets
  const done = async () => ({ ok: true })
  const refused = async () => ({ ok: false, status: 422, message: 'Sprint 14 is running. Complete it before starting another.' })
  let createOpen = $state(false)
  let editOpen = $state(false)
  let startOpen = $state(false)
  let failOpen = $state(false)
</script>

<section class="panel">
  <h2>Backlog parts (DESIGN 5.25)</h2>
  <p class="note">Sample content. The grip and the Move to menu show on hover and focus. Under 800 px (and the grip on any touch screen) there is no grip, rows are two lines and the menus are "⋯" buttons.</p>

  <div class="group">
    <h3>BacklogRow: full (movable), plain, read-only, the spot a picked-up row left</h3>
    <div class="rows">
      <BacklogRow ticket={tickets[0]} {targets} canMove />
      <BacklogRow ticket={tickets[1]} {targets} canMove />
      <BacklogRow ticket={tickets[2]} {targets} canMove />
      <BacklogRow ticket={tickets[0]} />
      <BacklogRow ticket={tickets[2]} canMove dragging {targets} />
    </div>
  </div>

  <div class="group">
    <h3>SprintBox: running (editor), planned with dates, planned and blocked by the running sprint, empty sprint, a viewer's box, dragged over</h3>
    <SprintBox sprint={sprint()} {tickets} canEdit {targetsFor} reportHref="#" onstart={() => {}} oncomplete={() => {}} onedit={() => {}} />
    <SprintBox sprint={sprint({ id: 15, name: 'Sprint 15', state: 'planned' })} tickets={[tickets[2]]} canEdit {targetsFor} reportHref="#" />
    <SprintBox sprint={sprint({ id: 16, name: 'Sprint 16', state: 'planned', starts_on: null, ends_on: null })} tickets={[]} canEdit blockedBy="Sprint 14" reportHref="#" />
    <SprintBox sprint={sprint({ id: 17, name: 'Sprint 17', state: 'planned' })} tickets={[]} reportHref="#" />
    <SprintBox sprint={sprint()} {tickets} reportHref="#" />
    <SprintBox sprint={sprint({ id: 15, name: 'Sprint 15', state: 'planned' })} tickets={[]} canEdit over reportHref="#" />
  </div>

  <div class="group">
    <h3>InlineConfirm, primary: starting a sprint before its start date (SprintBox shows it under the header)</h3>
    <InlineConfirm message="Sprint 15 is set to start on Dec 28. Start it today?" confirmLabel="Start today" confirmVariant="primary" onConfirm={() => {}} onCancel={() => {}} />
    <h3>SprintBox, the backlog: rows, empty (editor, with the Create ticket row), empty (viewer)</h3>
    <SprintBox tickets={[tickets[2], row(39, { title: 'Sample ticket 39' })]} canEdit {targetsFor} onquick={done} />
    <SprintBox tickets={[]} canEdit onquick={done} />
    <SprintBox tickets={[]} />
  </div>

  <div class="group">
    <h3>SprintDialog: create, edit, start (needs both dates), and one that the server refuses</h3>
    <div class="row">
      <Button onclick={() => (createOpen = true)}>Create sprint</Button>
      <Button onclick={() => (editOpen = true)}>Edit Sprint 15</Button>
      <Button onclick={() => (startOpen = true)}>Start Sprint 15</Button>
      <Button onclick={() => (failOpen = true)}>Start (refused)</Button>
    </div>
  </div>
</section>

<SprintDialog bind:open={createOpen} mode="create" onsubmit={done} />
<SprintDialog bind:open={editOpen} mode="edit" sprint={sprint({ id: 15, name: 'Sprint 15', goal: 'Polish', state: 'planned' })} onsubmit={done} />
<SprintDialog bind:open={startOpen} mode="start" sprint={sprint({ id: 15, name: 'Sprint 15', starts_on: null, ends_on: null, state: 'planned' })} onsubmit={done} />
<SprintDialog bind:open={failOpen} mode="start" sprint={sprint({ id: 15, name: 'Sprint 15', state: 'planned' })} onsubmit={refused} />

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

  .rows {
    border: 1px solid var(--line);
    border-radius: var(--r-3);
    overflow: hidden;
  }

  .row {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-4);
  }
</style>
