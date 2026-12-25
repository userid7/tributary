<script>
  import TicketTable from '../../parts/TicketTable.svelte'
  import TicketBulkBar from '../../parts/TicketBulkBar.svelte'

  // Sample content for the Showcase only: the checkboxes and the bulk bar of the ticket list (SPEC 17.6e, DESIGN 5.25).
  // There is no server here, so the bar's menus read "Could not load the choices", which is its error state.
  const todo = { id: 1, name: 'To do', category: 'todo' }
  const now = Math.floor(Date.now() / 1000)
  const row = (n, title, over = {}) => ({ id: 800 + n, key: `ENG-${n}`, number: n, space_key: 'eng', title, type: 'task', status: todo, assignee: null, priority: 'medium', updated_at: now - 600, fields: [], ...over })
  const rows = [row(21, 'Rotate the signing key (sample)'), row(22, 'Provision staging (sample)', { priority: 'high' }), row(23, 'Write the runbook (sample)')]
</script>

<section class="panel">
  <h2>Bulk edit in the ticket list (DESIGN 5.25)</h2>
  <p class="note">
    Editors get a checkbox on each row and one in the header for the rows shown; the bar after the list (sticky at the bottom of the screen) shows how many are selected with Status, Assignee, Sprint and Priority menus, Move to trash and Clear. Escape clears the selection. Sample content.
  </p>

  <div class="group">
    <h3>The bar with two tickets selected (no server here, so its choices cannot load)</h3>
    <TicketBulkBar spaceKey="eng" rows={rows.slice(0, 2)} onclear={() => {}} ondone={() => {}} />
  </div>

  <div class="group">
    <h3>The table with checkboxes: select rows and the bar loads after it, sticky at the bottom of the screen (its choices cannot load here)</h3>
    <TicketTable {rows} compact={false} spaceKey="eng" canEdit onchanged={() => {}} />
  </div>

  <div class="group">
    <h3>The phone rows with checkboxes</h3>
    <div class="phone"><TicketTable {rows} compact spaceKey="eng" canEdit onchanged={() => {}} /></div>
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
