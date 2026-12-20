<script>
  import EpicPicker from '../../parts/EpicPicker.svelte'
  import SprintPicker from '../../parts/SprintPicker.svelte'
  import EpicProgress from '../../parts/EpicProgress.svelte'
  import EpicList from '../../parts/EpicList.svelte'
  import EpicTickets from '../../parts/EpicTickets.svelte'
  import CustomFieldsManager from '../../parts/CustomFieldsManager.svelte'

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
  const ok = async () => ({ ok: true })
  const refuse = async () => ({ ok: false, message: 'prod is still used by tickets.' })
  const customFields = [
    { id: 11, name: 'Environment (sample)', kind: 'select', options: ['dev', 'staging', 'prod'], position: 0 },
    { id: 12, name: 'Estimate (sample)', kind: 'number', options: [], position: 1 },
    { id: 13, name: 'Reviewer (sample)', kind: 'user', options: [], position: 2 },
  ]
  const done = { id: 4, name: 'Done', category: 'done' }
  const rows = [
    { id: 401, key: 'ENG-50', number: 50, type: 'task', title: 'Write the form (sample)', status: done, points: 2 },
    { id: 402, key: 'ENG-51', number: 51, type: 'bug', title: 'Fix the redirect (sample)', status: todo, points: 6 },
  ]
  const epicRows = epics.map((e, i) => ({ ...e, number: [5, 9][i] }))
  const stats = { total: 9, done: 4, points: 30, donePoints: 12 }
  const progress = {
    'ENG-5': { status: 'ready', stats },
    'ENG-9': { status: 'loading' },
  }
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

  <div class="group">
    <h3>EpicProgress: with points, no points, no tickets, loading, error</h3>
    <div class="row">
      <div class="cell"><EpicProgress {stats} label="Progress of ENG-5" /></div>
      <div class="cell"><EpicProgress stats={{ total: 3, done: 2, points: 0, donePoints: 0 }} label="Progress of ENG-9" /></div>
      <div class="cell"><EpicProgress stats={{ total: 0, done: 0, points: 0, donePoints: 0 }} label="Progress of ENG-12" /></div>
      <div class="cell"><EpicProgress status="loading" label="Progress" /></div>
      <div class="cell"><EpicProgress status="error" label="Progress" /></div>
    </div>
  </div>

  <div class="group">
    <h3>EpicList (Epics screen): one epic ready, one still loading, one that failed</h3>
    <EpicList epics={[...epicRows, { ...epicRows[0], id: 212, key: 'ENG-12', number: 12, title: 'Reporting (sample)' }]} spaceKey="eng" progress={{ ...progress, 'ENG-12': { status: 'error' } }} />
  </div>

  <div class="group">
    <h3>EpicTickets (an epic's ticket view): ready, empty, loading, error</h3>
    <div class="row">
      <div class="cell wide"><EpicTickets spaceKey="eng" epicKey="ENG-5" {rows} /></div>
      <div class="cell wide"><EpicTickets spaceKey="eng" epicKey="ENG-5" rows={[]} /></div>
      <div class="cell wide"><EpicTickets spaceKey="eng" epicKey="ENG-5" status="loading" /></div>
      <div class="cell wide"><EpicTickets spaceKey="eng" epicKey="ENG-5" status="error" onretry={none} /></div>
    </div>
  </div>

  <div class="group">
    <h3>CustomFieldsManager (space settings, Tickets): Edit and Delete open strips; the second list refuses every change; the third is empty</h3>
    <CustomFieldsManager fields={customFields} onadd={ok} onedit={ok} onmove={ok} ondelete={ok} />
    <CustomFieldsManager fields={customFields} onadd={refuse} onedit={refuse} onmove={refuse} ondelete={refuse} />
    <CustomFieldsManager fields={[]} onadd={ok} onedit={ok} onmove={ok} ondelete={ok} />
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

  .cell.wide {
    width: var(--content-max);
    max-width: 100%;
  }
</style>
