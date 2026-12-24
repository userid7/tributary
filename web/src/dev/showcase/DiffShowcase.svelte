<script>
  import DiffView from '../../parts/DiffView.svelte'
  import ConflictPanel from '../../parts/ConflictPanel.svelte'

  // Sample content, not real people.
  const diff = {
    inline: [
      { op: 'equal', text: '## Deploying\n\nRun the ' },
      { op: 'delete', text: 'old' },
      { op: 'insert', text: 'new' },
      { op: 'equal', text: ' script, then check <b>the</b> dashboard.' },
    ],
    lines: [
      { op: 'equal', text: '## Deploying', old_no: 1, new_no: 1 },
      { op: 'equal', text: '', old_no: 2, new_no: 2 },
      { op: 'delete', text: 'Run the old script, then check <b>the</b> dashboard.', old_no: 3, new_no: null },
      { op: 'insert', text: 'Run the new script, then check <b>the</b> dashboard.', old_no: null, new_no: 3 },
    ],
  }
  const none = { inline: [{ op: 'equal', text: 'Same text' }], lines: [] }
  const noop = () => {}
</script>

<section class="panel">
  <h2>Diff view</h2>
  <p class="note">Diff operations drawn as text (DESIGN 5.8). Markup in the text stays visible as text.</p>

  <div class="group">
    <h3>Words (the default view)</h3>
    <DiffView {diff} />
  </div>

  <div class="group">
    <h3>Lines</h3>
    <DiffView {diff} mode="raw" />
  </div>

  <div class="group">
    <h3>No differences</h3>
    <DiffView diff={none} />
  </div>

  <div class="group">
    <h3>Save conflict</h3>
    <ConflictPanel name="Alice" theirs={diff} yours={diff} mine="Run the new script." onkeep={noop} ontake={noop} />
  </div>

  <div class="group">
    <h3>Save conflict, the two edits do not overlap</h3>
    <ConflictPanel name="Claude" via="deploy-bot" theirs={diff} yours={diff} mine="Run the new script." merged="Run the new script, then restart." onkeep={noop} onboth={noop} ontake={noop} />
  </div>

  <div class="group">
    <h3>Save conflict, saving my text</h3>
    <ConflictPanel name="Claude" via="deploy-bot" theirs={diff} yours={diff} mine="Run the new script." busy onkeep={noop} ontake={noop} />
  </div>

  <div class="group">
    <h3>Save conflict, keeping my text failed</h3>
    <ConflictPanel name="Alice" theirs={diff} yours={diff} mine="Run the new script." failed onkeep={noop} ontake={noop} />
  </div>
</section>

<style>
  .panel {
    padding: var(--s-5) 0;
    border-top: 1px solid var(--line);
  }

  .note {
    margin: 0 0 var(--s-4);
    color: var(--ink-muted);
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
