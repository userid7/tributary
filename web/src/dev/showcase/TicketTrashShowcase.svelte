<script>
  import Button from '../../ui/Button.svelte'
  import DeletePageDialog from '../../parts/DeletePageDialog.svelte'
  import TicketHeader from '../../parts/TicketHeader.svelte'
  import TrashList from '../../parts/TrashList.svelte'
  import { pushToast } from '../../ui/toast.svelte.js'

  const now = Math.floor(Date.now() / 1000)

  // Sample content, not real people.
  const page = { id: 7, space_key: 'eng', title: 'Login fails (sample)', slug: 'login-fails', watching: false, watchers: { count: 1, you: false } }
  const ticket = { key: 'ENG-42', type: 'bug', number: 42, parent: null }
  const trash = [
    { id: 11, title: 'Login fails (sample)', key: 'ENG-42', deleted_by: 'Alex (sample)', deleted_at: now - 3600, child_count: 1 },
    { id: 12, title: 'Draft notes (sample)', key: null, deleted_by: 'Alex (sample)', deleted_at: now - 86400, child_count: 0 },
  ]

  let plainOpen = $state(false)
  let subtasksOpen = $state(false)
  let adminOpen = $state(false)
  let failOpen = $state(false)
</script>

<section class="panel">
  <h2>Ticket trash, watch and Undo</h2>
  <p class="note">
    The ticket title row with Watch, the More menu (History, Download Markdown, Print or save as PDF, Move to trash for editors) and Edit (under 1024 px the status, More and Edit), the ticket wording of the confirm dialog, the Undo toast (space admins, 10 s) and a trashed ticket with its key. Sample content.
  </p>

  <div class="group">
    <h3>Title row, editor</h3>
    <TicketHeader {ticket} {page} spaceKey="eng" canEdit onwatch={() => {}} ontrash={() => (plainOpen = true)} />
  </div>
  <div class="group">
    <h3>Title row, viewer (Watch and More)</h3>
    <TicketHeader {ticket} page={{ ...page, watching: true }} spaceKey="eng" onwatch={() => {}} />
  </div>

  <div class="group">
    <h3>Confirm dialog</h3>
    <div class="row">
      <Button variant="destructive" onclick={() => (plainOpen = true)}>Ticket, no sub-tasks (editor, no Undo)</Button>
      <Button variant="destructive" onclick={() => (subtasksOpen = true)}>Ticket with 2 sub-tasks</Button>
      <Button variant="destructive" onclick={() => (adminOpen = true)}>Space admin (Undo toast)</Button>
      <Button variant="secondary" onclick={() => (failOpen = true)}>Server error</Button>
    </div>
    <DeletePageDialog bind:open={plainOpen} {page} ticket={{ key: 'ENG-42', subtasks: 0 }} ondelete={async () => ({ ok: true })} />
    <DeletePageDialog bind:open={subtasksOpen} {page} ticket={{ key: 'ENG-42', subtasks: 2 }} ondelete={async () => ({ ok: true })} />
    <DeletePageDialog
      bind:open={adminOpen}
      {page}
      ticket={{ key: 'ENG-42', subtasks: 0 }}
      ondelete={async () => ({ ok: true, undo: async () => (pushToast({ message: 'Sample: restored.' }), { ok: true }) })}
    />
    <DeletePageDialog bind:open={failOpen} {page} ticket={{ key: 'ENG-42', subtasks: 0 }} ondelete={async () => ({ ok: false, status: 500, code: 'http_error', message: 'offline' })} />
  </div>

  <div class="group">
    <h3>Trash list with a ticket row</h3>
    <TrashList pages={trash} onrestore={() => {}} onpurge={() => {}} />
  </div>
</section>

<style>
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

  .group {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
  }

  .row {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-2);
  }
</style>
