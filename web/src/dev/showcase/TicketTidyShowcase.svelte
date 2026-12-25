<script>
  import TicketStatus from '../../parts/TicketStatus.svelte'
  import TicketSubtasks from '../../parts/TicketSubtasks.svelte'
  import CopyButton from '../../ui/CopyButton.svelte'
  import Icon from '../../ui/Icon.svelte'

  const statuses = [
    { id: 1, name: 'To do', category: 'todo', position: 0 },
    { id: 2, name: 'In progress', category: 'in_progress', position: 1 },
    { id: 4, name: 'Done', category: 'done', position: 2 },
  ]
  const ticket = { status: statuses[1] }
  const subtasks = [{ id: 1, key: 'ENG-43', title: 'Write the test', type: 'subtask', status: statuses[0] }]
  const ok = async () => ({ ok: true })
  const slow = () => new Promise(() => {})
  const fail = async () => ({ ok: false, message: 'Status not changed. Check your connection and try again.' })
</script>

{#snippet copyIcon(copied)}<Icon name={copied ? 'check' : 'copy'} />{/snippet}

<section>
  <h2>Ticket view, tidy-up</h2>
  <div class="group">
    <h3>TicketStatus: editor (saves), saving (never answers), refused, viewer</h3>
    <TicketStatus {ticket} {statuses} canEdit onpatch={ok} />
    <TicketStatus {ticket} {statuses} canEdit onpatch={slow} />
    <TicketStatus {ticket} {statuses} canEdit onpatch={fail} />
    <TicketStatus {ticket} />
  </div>
  <div class="group">
    <h3>Sub-tasks: empty (editor), empty (viewer), with rows</h3>
    <TicketSubtasks subtasks={[]} spaceKey="eng" canAdd onadd={() => {}} />
    <TicketSubtasks subtasks={[]} spaceKey="eng" />
    <TicketSubtasks {subtasks} spaceKey="eng" canAdd onadd={() => {}} />
  </div>
  <div class="group">
    <h3>CopyButton, icon only (press for the check)</h3>
    <CopyButton text="ENG-42" label="Copy key ENG-42" size="mini" icon={copyIcon} />
  </div>
</section>

<style>
  .group {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
    margin-bottom: var(--s-5);
  }
</style>
