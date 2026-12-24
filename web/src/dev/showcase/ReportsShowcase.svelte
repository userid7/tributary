<script>
  import ReportCard from '../../parts/ReportCard.svelte'
  import DataTable from '../../ui/DataTable.svelte'

  // Sample numbers, not a real team.
  const columns = [{ key: 'name', label: 'Sprint' }, { key: 'committed', label: 'Committed' }, { key: 'completed', label: 'Completed' }]
  const rows = [{ name: 'Sprint 3', committed: 30, completed: 23 }, { name: 'Sprint 4', committed: 24, completed: 24 }]
  const legend = [{ label: 'Committed', tone: 'low' }, { label: 'Completed', tone: 'high' }]
</script>

<section class="panel">
  <h2>Report card</h2>
  <p class="note">The frame of each report on the Reports tab: the question, one sentence, the chart, a legend and the numbers.</p>
  <div class="group">
    <h3>Ready (the table opens under Show the numbers)</h3>
    <ReportCard title="How much did we finish in each sprint?" summary="Last 2 sprints: 23.5 points done on average, between 23 and 24." {legend}>
      <p class="note">Chart goes here.</p>
      {#snippet table()}<DataTable {columns} {rows} rowKey="name" label="Velocity numbers" />{/snippet}
    </ReportCard>
  </div>
  <div class="group">
    <h3>Busy (new numbers on the way, the old chart stays)</h3>
    <ReportCard title="How is work moving from to do to done?" summary="Now: 18 to do, 7 in progress, 12 done." busy {legend}>
      <p class="note">Chart goes here.</p>
    </ReportCard>
  </div>
  <div class="group">
    <h3>Loading</h3>
    <ReportCard title="How much did we finish in each sprint?" status="loading" loading="Loading velocity…" />
  </div>
  <div class="group">
    <h3>Empty</h3>
    <ReportCard title="How much did we finish in each sprint?" status="empty" empty={{ title: 'No finished sprints yet.', cause: 'Velocity shows up after you complete a sprint.', action: { label: 'Open the Backlog', href: '/s/eng/tickets/backlog' } }} />
  </div>
  <div class="group">
    <h3>Error</h3>
    <ReportCard title="How much did we finish in each sprint?" status="error" error={{ title: "Couldn't load velocity." }} onretry={() => {}} />
  </div>
</section>

<style>
  .panel {
    padding: var(--s-5) 0;
    border-top: 1px solid var(--line);
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
  }

  h2 {
    margin: 0;
  }

  h3 {
    margin: 0;
    font-size: var(--t-small);
    font-weight: 600;
    color: var(--ink-muted);
  }

  .note {
    margin: 0;
    color: var(--ink-muted);
  }

  .group {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
  }
</style>
