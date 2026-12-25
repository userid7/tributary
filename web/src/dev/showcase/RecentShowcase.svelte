<script>
  import RecentChanges from '../../parts/RecentChanges.svelte'
  import ChangeRun from '../../parts/ChangeRun.svelte'

  // Sample content for the Showcase only.
  const now = Math.floor(Date.now() / 1000)
  const sampleChanges = [
    {
      page_id: 14,
      slug: 'deploy-guide',
      title: 'Deploy guide',
      space_key: 'eng',
      space_name: 'Engineering',
      version: 14,
      actor: 'Alex (sample)',
      via: 'Claude Code',
      at: now - 7200,
      summary: 'Document rollback steps',
    },
    {
      page_id: 9,
      slug: 'incident-checklist',
      title: 'Incident checklist',
      space_key: 'ops',
      space_name: 'Operations',
      version: 1,
      actor: 'Blake (sample)',
      via: null,
      at: now - 86400,
      summary: '',
    },
    {
      page_id: 3,
      slug: 'onboarding',
      title: 'Onboarding',
      space_key: 'hr',
      space_name: 'People',
      version: 4,
      actor: 'Casey (sample)',
      via: null,
      at: now - 5 * 86400,
      summary: 'Update laptop setup notes',
    },
  ]

  const sampleRun = [1, 2, 3].map((id) => ({ ...sampleChanges[0], page_id: id, title: `Sample task ${id}`, version: 1, summary: '', at: now - id * 300 }))
</script>

<section class="panel">
  <h2>Recent changes (DESIGN 5.15)</h2>
  <p class="note">Day-grouped edits across visible spaces with the compact ActorLine, folded runs, Show older changes, empty, loading, and error states. Sample content.</p>

  <div class="group">
    <h3>Populated list with Show older changes</h3>
    <RecentChanges
      changes={sampleChanges}
      hasMore={true}
      nowSec={now}
      onshowmore={() => {}}
    />
  </div>

  <div class="group">
    <h3>A folded run, closed</h3>
    <ChangeRun run={sampleRun} />
  </div>

  <div class="group">
    <h3>A folded run, open</h3>
    <ChangeRun run={sampleRun} open={true} />
  </div>

  <div class="group">
    <h3>Empty state</h3>
    <RecentChanges changes={[]} />
  </div>

  <div class="group">
    <h3>Loading state</h3>
    <RecentChanges status="loading" loadingDelay={0} />
  </div>

  <div class="group">
    <h3>Error state</h3>
    <RecentChanges status="error" onretry={() => {}} />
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

  h2 {
    margin: 0;
    font-size: var(--t-h2);
    line-height: var(--t-h2-lh);
    letter-spacing: var(--t-h2-ls);
    font-weight: 600;
  }

  h3 {
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    font-weight: 600;
    color: var(--ink-muted);
  }

  .note {
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
  }

  .group {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
  }
</style>
