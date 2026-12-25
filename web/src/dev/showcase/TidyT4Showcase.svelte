<script>
  import SaveBar from '../../parts/SaveBar.svelte'
  import AssignedBlock from '../../parts/AssignedBlock.svelte'
  import SearchResults from '../../parts/SearchResults.svelte'
  import Button from '../../ui/Button.svelte'
  import Dialog from '../../ui/Dialog.svelte'

  // Sample content, not real tickets.
  const row = (n, over) => ({
    id: n,
    key: `ENG-${n}`,
    space_key: 'eng',
    number: n,
    type: 'task',
    title: 'Rotate the deploy key',
    priority: 'medium',
    status: { name: 'To do', category: 'todo' },
    assignee: { display_name: 'Rina Putri' },
    blocked_by: [],
    ...over,
  })
  const rows = [
    row(4),
    row(9, { type: 'bug', priority: 'highest', blocked_by: ['ENG-3'], status: { name: 'In progress', category: 'in_progress' }, title: 'The nightly export fails when a space holds more than ten thousand attachments' }),
    row(12, { priority: 'low', assignee: null }),
  ]

  let sheet = $state(false)
  const noop = () => {}
</script>

<section class="panel">
  <h2>Tidy-up: save bar, assigned rows, sheet, one-space search</h2>

  <div class="group">
    <h3>SaveBar: ready, saving with a draft state, editor still loading</h3>
    <SaveBar><Button variant="primary">Save page</Button><Button>Cancel</Button></SaveBar>
    <SaveBar><Button variant="primary" loading>Saving…</Button><Button>Cancel</Button><span>Draft saved on this device.</span></SaveBar>
    <SaveBar><Button variant="primary" disabled>Save page</Button><Button>Cancel</Button></SaveBar>
  </div>

  <div class="group">
    <h3>Assigned rows: plain, urgent and blocked with a long title, low and unassigned</h3>
    <AssignedBlock status="ready" items={rows} />
  </div>

  <div class="group">
    <h3>Dialog as a sheet (full screen under 800 px)</h3>
    <Button onclick={() => (sheet = true)}>Open the sheet</Button>
    <Dialog bind:open={sheet} sheet title="Create ticket">
      <p>Body</p>
      {#snippet footer()}<Button onclick={() => (sheet = false)}>Cancel</Button>{/snippet}
    </Dialog>
  </div>

  <div class="group">
    <h3>Search with one space: no Space select</h3>
    <SearchResults status="idle" query="" spaces={[{ key: 'eng', name: 'Engineering' }]} onspacechange={noop} />
  </div>
</section>

<style>
  .panel {
    padding: var(--s-5) 0;
    border-top: 1px solid var(--line);
  }

  .group {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
    margin-bottom: var(--s-5);
  }

  h2,
  h3 {
    margin: 0;
  }

  h3 {
    font-size: var(--t-small);
    color: var(--ink-muted);
  }
</style>
