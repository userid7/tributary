<script>
  import TicketKey from '../../parts/TicketKey.svelte'
  import StatusLozenge from '../../parts/StatusLozenge.svelte'
  import PriorityIcon from '../../parts/PriorityIcon.svelte'
  import TicketTypeIcon from '../../parts/TicketTypeIcon.svelte'
  import TicketTable from '../../parts/TicketTable.svelte'
  import TicketFilters from '../../parts/TicketFilters.svelte'
  import TicketFields from '../../parts/TicketFields.svelte'
  import StatusPicker from '../../parts/StatusPicker.svelte'
  import TicketSubtasks from '../../parts/TicketSubtasks.svelte'
  import TicketActivity from '../../parts/TicketActivity.svelte'
  import StatusManager from '../../parts/StatusManager.svelte'
  import AssignedBlock from '../../parts/AssignedBlock.svelte'
  import CreateTicketDialog from '../../parts/CreateTicketDialog.svelte'
  import Button from '../../ui/Button.svelte'
  import { typeOrder, priorityOrder } from '../../app/strings/tickets.js'

  const now = Math.floor(Date.now() / 1000)
  const statuses = [
    { id: 1, name: 'To do', category: 'todo' },
    { id: 2, name: 'In progress', category: 'in_progress' },
    { id: 3, name: 'In review', category: 'in_progress' },
    { id: 4, name: 'Done', category: 'done' },
  ]
  const row = (n, over = {}) => ({
    id: n, key: `ENG-${n}`, number: n, space_key: 'eng', title: `Sample ticket ${n}`, type: 'task',
    status: { id: 1, name: 'To do', category: 'todo' }, assignee: null, priority: 'medium', points: null, updated_at: now - n * 3600, ...over,
  })
  const rows = [
    row(42, { type: 'bug', priority: 'highest', assignee: { username: 'rina', display_name: 'Rina Putri (sample)' }, points: 3, status: statuses[1] }),
    row(41, { type: 'story', priority: 'low', status: statuses[3], points: 5.5 }),
    row(40),
  ]
  const ref = (n, over = {}) => ({ id: 200 + n, key: `ENG-${n}`, title: `Sample ticket ${n}`, type: 'task', status: statuses[0], ...over })
  const ticket = {
    key: 'ENG-42', number: 42, type: 'bug', status: statuses[1], assignee: { username: 'rina', display_name: 'Rina Putri (sample)' },
    reporter: { username: 'ed', display_name: 'Ed Santoso (sample)' }, priority: 'high', labels: ['auth', 'web'], due: '2026-12-01', points: 3,
    epic: ref(5, { type: 'epic' }), parent: null, subtasks: [], resolved_at: null,
  }
  const empty = { ...ticket, assignee: null, labels: [], due: null, points: null, epic: null }
  const ok = async () => ({ ok: true })
  const fail = async () => ({ ok: false, message: 'An epic cannot belong to an epic.' })
  const slow = () => new Promise(() => {})
  let createOpen = $state(false)
  let subtaskOpen = $state(false)
  let failOpen = $state(false)
  let filters = $state({ category: 'open' })
  let sort = $state('updated')
  const items = [
    { id: 'v3', kind: 'version', at: now - 120, who: 'Ed (sample)', text: 'edited the text (v3)', href: '#' },
    { id: 'c1', kind: 'comment', at: now - 900, who: 'Rina (sample)', text: 'commented', href: '#' },
    { id: 'e1', kind: 'event', at: now - 3600, who: 'Rina (sample)', text: 'changed status from To do to In progress' },
    { id: 'v1', kind: 'version', at: now - 86400, who: 'Ed (sample)', text: 'created this ticket' },
  ]
</script>

<section class="panel">
  <h2>Ticket primitives (DESIGN 5.25)</h2>
  <p class="note">Sample content. Icons stand alone with an accessible name; the lozenge follows the status category.</p>

  <div class="group">
    <h3>TicketKey: muted, strong, link, resolved link, missing</h3>
    <div class="row">
      <TicketKey ticketKey="ENG-42" />
      <TicketKey ticketKey="ENG-42" strong />
      <TicketKey ticketKey="ENG-42" href="/s/eng/t/42" />
      <TicketKey ticketKey="ENG-41" href="/s/eng/t/41" resolved />
      <TicketKey ticketKey="ENG-999" missing />
    </div>
  </div>

  <div class="group">
    <h3>StatusLozenge: To do, In progress, Done, long custom name</h3>
    <div class="row">
      <StatusLozenge name="To do" category="todo" />
      <StatusLozenge name="In progress" category="in_progress" />
      <StatusLozenge name="In review" category="in_progress" />
      <StatusLozenge name="Done" category="done" />
      <StatusLozenge name="Waiting for the vendor to answer" category="todo" />
    </div>
  </div>

  <div class="group">
    <h3>TicketTypeIcon: every type</h3>
    <div class="row">
      {#each typeOrder as type (type)}<TicketTypeIcon {type} />{/each}
    </div>
  </div>

  <div class="group">
    <h3>PriorityIcon: every priority</h3>
    <div class="row">
      {#each priorityOrder as priority (priority)}<PriorityIcon {priority} />{/each}
    </div>
    <h3>PriorityIcon with the word (lists, board cards, phone rows)</h3>
    <div class="row">
      {#each priorityOrder as priority (priority)}<PriorityIcon {priority} word />{/each}
    </div>
  </div>

  <div class="group">
    <h3>StatusPicker: interactive lozenge (click or Enter opens the menu), saving</h3>
    <div class="row">
      <StatusPicker status={statuses[1]} {statuses} onpick={() => {}} />
      <StatusPicker status={statuses[0]} {statuses} pending={statuses[1]} onpick={() => {}} />
    </div>
  </div>

  <div class="group">
    <h3>TicketTable: sorted by {sort}, and the empty-points and unassigned cells</h3>
    <TicketTable {rows} {sort} onsort={(key) => (sort = key)} />
  </div>

  <div class="group">
    <h3>TicketFilters: open by default, Clear filters when narrowed</h3>
    <TicketFilters {filters} {statuses} onchange={(f) => (filters = f)} onclear={filters.type ? () => (filters = { category: 'open' }) : undefined} />
  </div>

  <div class="group">
    <h3>TicketFields: editor (saves), editor (refused), editor (saving forever), viewer, empty values</h3>
    <div class="fields">
      <TicketFields {ticket} spaceKey="eng" {statuses} canEdit onpatch={ok} />
      <TicketFields {ticket} spaceKey="eng" {statuses} canEdit onpatch={fail} />
      <TicketFields {ticket} spaceKey="eng" {statuses} canEdit onpatch={slow} />
      <TicketFields {ticket} spaceKey="eng" {statuses} onpatch={ok} />
      <TicketFields ticket={empty} spaceKey="eng" {statuses} canEdit onpatch={ok} />
    </div>
  </div>

  <div class="group">
    <h3>TicketSubtasks: with rows (editor), empty (viewer)</h3>
    <TicketSubtasks subtasks={[ref(43, { type: 'subtask' }), ref(44, { type: 'subtask', status: statuses[3] })]} spaceKey="eng" canAdd onadd={() => {}} />
    <TicketSubtasks subtasks={[]} spaceKey="eng" />
  </div>

  <div class="group">
    <h3>TicketActivity: ready, loading, partial, empty</h3>
    <TicketActivity {items} />
    <TicketActivity items={items.slice(2)} status="loading" />
    <TicketActivity items={items.slice(2)} status="partial" />
    <TicketActivity items={[]} />
  </div>

  <div class="group">
    <h3>StatusManager (space settings, Tickets): Edit and Delete open strips; the second list refuses every change</h3>
    <StatusManager statuses={statuses} onadd={ok} onedit={ok} onmove={ok} ondelete={ok} />
    <StatusManager statuses={statuses} onadd={fail} onedit={fail} onmove={fail} ondelete={fail} />
  </div>

  <div class="group">
    <h3>AssignedBlock (Home): ready, error; renders nothing when empty or loading</h3>
    <AssignedBlock status="ready" items={rows} />
    <AssignedBlock status="error" onretry={() => {}} />
    <AssignedBlock status="ready" items={[]} />
  </div>

  <div class="group">
    <h3>CreateTicketDialog: new ticket (starts on Title, rich editor, scrolls with Create in view; type a title and press Escape for the Discard this ticket? strip), sub-task (parent named), creation that fails (text kept)</h3>
    <div class="row">
      <Button onclick={() => (createOpen = true)}>Create ticket</Button>
      <Button onclick={() => (subtaskOpen = true)}>Add sub-task</Button>
      <Button onclick={() => (failOpen = true)}>Create ticket that fails</Button>
    </div>
  </div>
</section>

<CreateTicketDialog bind:open={createOpen} spaceKey="eng" {statuses} oncreate={ok} />
<CreateTicketDialog bind:open={subtaskOpen} spaceKey="eng" {statuses} parent={{ key: 'ENG-42', title: 'Sample ticket 42' }} oncreate={ok} />
<CreateTicketDialog bind:open={failOpen} spaceKey="eng" {statuses} oncreate={async () => ({ ok: false })} />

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

  .fields {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    gap: var(--s-4);
  }

  .fields > :global(*) {
    width: var(--field-panel-w);
  }

  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-4);
  }
</style>
