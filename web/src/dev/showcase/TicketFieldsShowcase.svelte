<script>
  import EpicPicker from '../../parts/EpicPicker.svelte'
  import SprintPicker from '../../parts/SprintPicker.svelte'

  const todo = { id: 1, name: 'To do', category: 'todo' }
  const epics = [
    { id: 205, key: 'ENG-5', title: 'Login rework (sample)', type: 'epic', status: todo },
    { id: 209, key: 'ENG-9', title: 'Billing overhaul (sample)', type: 'epic', status: { id: 4, name: 'Done', category: 'done' } },
  ]
  const sprints = [
    { id: 3, name: 'Sprint 14', state: 'active' },
    { id: 4, name: 'Sprint 15', state: 'planned' },
  ]
  const none = () => {}
</script>

<section class="panel">
  <h2>Epic, sprint and custom fields (DESIGN 5.25)</h2>
  <p class="note">Sample content. The pickers open inside a field row of the ticket view; they are shown bare here.</p>

  <div class="group">
    <h3>EpicPicker: ready, with the current epic (Remove from epic), loading, error, no epics in the space</h3>
    <div class="row">
      <div class="cell"><EpicPicker {epics} onpick={none} /></div>
      <div class="cell"><EpicPicker {epics} current="ENG-5" onpick={none} /></div>
      <div class="cell"><EpicPicker status="loading" onpick={none} /></div>
      <div class="cell"><EpicPicker status="error" onpick={none} onretry={none} /></div>
      <div class="cell"><EpicPicker epics={[]} onpick={none} /></div>
    </div>
  </div>

  <div class="group">
    <h3>SprintPicker: ready (planned and active), a ticket in a closed sprint, loading, error</h3>
    <div class="row">
      <div class="cell"><SprintPicker {sprints} onpick={none} /></div>
      <div class="cell"><SprintPicker {sprints} current={{ id: 2, name: 'Sprint 13' }} onpick={none} /></div>
      <div class="cell"><SprintPicker status="loading" onpick={none} /></div>
      <div class="cell"><SprintPicker status="error" onpick={none} onretry={none} /></div>
    </div>
  </div>
</section>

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

  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    gap: var(--s-4);
  }

  .cell {
    width: var(--field-panel-w);
  }
</style>
