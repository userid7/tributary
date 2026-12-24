<script>
  import QuickCreate from '../../parts/QuickCreate.svelte'

  const ok = async () => ({ ok: true })
  const refused = async () => ({ ok: false, message: 'The type is task, story, bug, epic or subtask.' })
  const offline = async () => ({ ok: false })
  let open = $state(true)
  let typed = $state('Fix the login redirect')
</script>

<section class="panel">
  <h2>QuickCreate row (DESIGN 5.25)</h2>
  <p class="note">The Create ticket row at the end of a backlog box and a board column. Enter creates and keeps the field; Escape, or leaving it empty, closes it. Sample content.</p>

  <div class="row">
    <div class="group">
      <h3>Closed</h3>
      <QuickCreate where="Sprint 14" onsubmit={ok} />
    </div>
    <div class="group">
      <h3>Open, empty</h3>
      <QuickCreate where="Sprint 14" onsubmit={ok} open />
    </div>
    <div class="group">
      <h3>Open, typed (interactive, Enter creates)</h3>
      <QuickCreate where="Sprint 14" onsubmit={ok} bind:open bind:title={typed} />
    </div>
    <div class="group">
      <h3>Server refuses (the title stays)</h3>
      <QuickCreate where="Sprint 14" onsubmit={refused} open title="Bad ticket" />
    </div>
    <div class="group">
      <h3>Offline (generic message, the title stays)</h3>
      <QuickCreate where="Backlog" onsubmit={offline} open title="Another ticket" />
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
    font-size: var(--t-ui);
    font-weight: 600;
  }

  .note {
    margin: 0;
    color: var(--ink-muted);
    font-size: var(--t-small);
  }

  .row {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-4);
  }

  .group {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
    width: 22rem;
    max-width: 100%;
  }
</style>
