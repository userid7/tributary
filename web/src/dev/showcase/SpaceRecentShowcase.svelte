<script>
  import SpaceRecent from '../../parts/SpaceRecent.svelte'

  // Sample content for the Showcase only: the loader is replaced so every state shows without a server.
  const now = Math.floor(Date.now() / 1000)
  const sample = [
    { page_id: 14, slug: 'deploy-guide', title: 'Deploy guide', space_key: 'eng', space_name: 'Engineering', version: 14, actor: 'Alex (sample)', via: 'Claude Code', at: now - 7200, summary: 'Document rollback steps' },
    { page_id: 9, slug: 'incident-checklist', title: 'Incident checklist', space_key: 'eng', space_name: 'Engineering', version: 1, actor: 'Blake (sample)', via: null, at: now - 86400, summary: '' },
  ]
  const ready = async () => ({ ok: true, data: { changes: sample, next_cursor: null } })
  const empty = async () => ({ ok: true, data: { changes: [], next_cursor: null } })
  const failed = async () => ({ ok: false, status: 500, message: 'x' })
  const waiting = () => new Promise(() => {})
</script>

<section class="panel">
  <h2>Space recent changes (DESIGN 5.22)</h2>
  <p class="note">The newest 10 changes of one space, on its home. Sample content.</p>

  <div class="group">
    <h3>Ready</h3>
    <SpaceRecent spaceKey="eng" load={ready} />
  </div>
  <div class="group">
    <h3>Empty</h3>
    <SpaceRecent spaceKey="eng" load={empty} />
  </div>
  <div class="group">
    <h3>Loading</h3>
    <SpaceRecent spaceKey="eng" load={waiting} />
  </div>
  <div class="group">
    <h3>Error</h3>
    <SpaceRecent spaceKey="eng" load={failed} />
  </div>
</section>

<style>
  .panel {
    padding: var(--s-5) 0;
    border-top: 1px solid var(--line);
  }

  .note {
    color: var(--ink-muted);
    font-size: var(--t-ui);
  }

  .group {
    margin-top: var(--s-4);
  }
</style>
