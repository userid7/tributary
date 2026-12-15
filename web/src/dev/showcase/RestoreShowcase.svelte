<script>
  import RestoreAction from '../../parts/RestoreAction.svelte'

  // Sample content, not real people.
  const ok = async () => ({ ok: true })
  const fails = async () => ({ ok: false })
</script>

<section class="panel">
  <h2>Restore action</h2>
  <p class="note">Editors see the button; it asks before saving. Viewers see nothing.</p>
  <div class="group">
    <h3>Restores</h3>
    <div><RestoreAction version={3} onrestore={ok} /></div>
  </div>
  <div class="group">
    <h3>Fails (dialog stays open with the error)</h3>
    <div><RestoreAction version={3} onrestore={fails} /></div>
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
