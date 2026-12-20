<script>
  import SprintHeader from '../../parts/SprintHeader.svelte'
  import CompleteSprintDialog from '../../parts/CompleteSprintDialog.svelte'
  import BoardFilters from '../../parts/BoardFilters.svelte'
  import ColumnTabs from '../../parts/ColumnTabs.svelte'
  import Button from '../../ui/Button.svelte'

  const statuses = [
    { id: 1, name: 'To do' },
    { id: 2, name: 'In progress' },
    { id: 4, name: 'Done' },
  ]
  const epics = [{ key: 'ENG-5', title: 'Login rework (sample)' }, { key: 'ENG-9', title: 'Billing overhaul (sample)' }]
  const totals = { tickets: 11, done_tickets: 8, points: 30, done_points: 9 }
  const sprint = (over = {}) => ({ id: 14, name: 'Sprint 14', goal: 'Ship the board and the backlog.', starts_on: '2099-12-14', ends_on: '2099-12-25', state: 'active', totals, ...over })
  const planned = [{ id: 15, name: 'Sprint 15' }, { id: 16, name: 'Sprint 16' }]
  let filters = $state({ category: 'open' })
  let phone = $state(2)
  let completeOpen = $state(false)
  let allDoneOpen = $state(false)
  let failOpen = $state(false)
  const done = async () => ({ ok: true })
  const refused = async () => ({ ok: false, status: 422, message: 'Only the active sprint can close.' })

</script>

<section class="panel">
  <h2>Board screen parts (DESIGN 5.25)</h2>
  <p class="note">Sample content. The sprint header, the complete-sprint dialog, the board filters and the phone's column tabs.</p>

  <div class="group">
    <h3>SprintHeader: running (editor), running (viewer), past its end date, no sprint, planned, closed</h3>
    <SprintHeader spaceKey="eng" sprint={sprint()} {totals} canEdit current="Board" oncomplete={() => {}} oncreate={() => {}} reportHref="#" />
    <SprintHeader spaceKey="eng" sprint={sprint()} {totals} current="Board" reportHref="#" />
    <SprintHeader spaceKey="eng" sprint={sprint({ starts_on: '2020-01-06', ends_on: '2020-01-17' })} totals={{ ...totals, points: 0 }} canEdit current="Board" oncomplete={() => {}} />
    <SprintHeader spaceKey="eng" sprint={null} canEdit current="Board" oncreate={() => {}} />
    <SprintHeader spaceKey="eng" sprint={sprint({ state: 'planned', starts_on: null, ends_on: null, goal: '' })} current="Sprint report" />
    <SprintHeader spaceKey="eng" sprint={sprint({ state: 'closed' })} {totals} current="Sprint report" />
  </div>

  <div class="group">
    <h3>CompleteSprintDialog: unfinished tickets with planned sprints, all done, a refusal</h3>
    <div class="row">
      <Button onclick={() => (completeOpen = true)}>Complete Sprint 14</Button>
      <Button onclick={() => (allDoneOpen = true)}>Complete (all done)</Button>
      <Button onclick={() => (failOpen = true)}>Complete (refused)</Button>
    </div>
  </div>

  <div class="group">
    <h3>BoardFilters: none set, narrowed (Clear filters), with an epic chosen</h3>
    <BoardFilters spaceKey="eng" {epics} {filters} onchange={(f) => (filters = f)} />
    <BoardFilters spaceKey="eng" {epics} filters={{ category: 'open', assignee: 'me', type: 'bug', label: 'web', epic: 'ENG-5' }} onchange={() => {}} onclear={() => {}} />
  </div>

  <div class="group">
    <h3>ColumnTabs (phone only, under 640 px): the selected column is {phone}</h3>
    <ColumnTabs items={statuses.map((s) => ({ id: s.id, name: s.name, count: s.id }))} current={phone} onselect={(id) => (phone = id)} />
  </div>
</section>

<CompleteSprintDialog bind:open={completeOpen} sprint={sprint()} {totals} {planned} oncomplete={done} />
<CompleteSprintDialog bind:open={allDoneOpen} sprint={sprint()} totals={{ ...totals, done_tickets: 11 }} {planned} oncomplete={done} />
<CompleteSprintDialog bind:open={failOpen} sprint={sprint()} {totals} {planned} oncomplete={refused} />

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
    gap: var(--s-4);
  }
</style>
