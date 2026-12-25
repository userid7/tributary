<script>
  import TicketTable from '../../parts/TicketTable.svelte'
  import Button from '../../ui/Button.svelte'
  import { select } from '../../app/selectMode.svelte.js'

  // Sample content for the Showcase only (tidy-up round, DESIGN 7.1 P7): select mode on the phone list.
  const rows = [31, 32].map((n) => ({
    id: 900 + n, key: `ENG-${n}`, number: n, space_key: 'eng', type: 'task', title: `Sample ticket ${n}`,
    status: { id: 1, name: 'To do', category: 'todo' }, assignee: null, priority: n === 31 ? 'high' : 'medium', updated_at: 1, fields: [],
  }))
</script>

<section class="panel">
  <h2>Phone ticket list: select mode (DESIGN 7.1 P7)</h2>
  <p class="note">
    In the app the Select button sits beside Filters. The board's More menu, the backlog's "⋯" menus and the Audit log's Filters sheet show when the
    Narrow layout switch of the Mobile section is on. Sample content.
  </p>
  <div class="phone">
    <Button variant="ghost" aria-pressed={select.on} onclick={() => (select.on = !select.on)}>Select</Button>
    <TicketTable {rows} compact canEdit spaceKey="eng" onchanged={() => {}} />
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

  h2 {
    margin: 0;
  }

  .note {
    margin: 0;
    font-size: var(--t-small);
    color: var(--ink-muted);
  }

  .phone {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--s-2);
    width: var(--phone-frame-w);
    max-width: 100%;
  }

  .phone :global(.rows) {
    align-self: stretch;
  }
</style>
