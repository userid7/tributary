<script>
  import RightRail from '../../parts/RightRail.svelte'

  let activeId = $state('overview')

  const sampleHeadings = [
    { level: 1, text: 'Release checklist', id: 'release-checklist' },
    { level: 2, text: 'Overview', id: 'overview' },
    { level: 3, text: 'Prerequisites', id: 'prerequisites' },
    { level: 3, text: 'Database backup', id: 'database-backup' },
    { level: 2, text: 'Rollback plan', id: 'rollback-plan' },
  ]

  const sampleBacklinks = [
    { id: 12, space_key: 'eng', title: 'Production runbook', slug: 'production-runbook' },
    { id: 19, space_key: 'ops', title: 'On-call rota', slug: 'on-call-rota' },
    { id: 24, space_key: 'eng', title: 'Service architecture', slug: 'service-architecture' },
  ]
</script>

<section class="panel">
  <h2>Right rail: On this page and Linked from (DESIGN 5.5, 6)</h2>
  <p class="note">
    224 px sticky rail on wide screens, stacked with a line divider under 1180 px. Empty sections hide automatically.
  </p>

  <div class="grid">
    <div class="rail-box">
      <h3>Both sections (interactive active heading)</h3>
      <div class="rail-frame">
        <RightRail
          headings={sampleHeadings}
          linkedFrom={sampleBacklinks}
          currentSpaceKey="eng"
          {activeId}
          onselect={(id) => (activeId = id)}
        />
      </div>
    </div>

    <div class="rail-box">
      <h3>On this page only (Linked from hidden when empty)</h3>
      <div class="rail-frame">
        <RightRail headings={sampleHeadings} linkedFrom={[]} currentSpaceKey="eng" />
      </div>
    </div>

    <div class="rail-box">
      <h3>Linked from only (On this page hidden when empty)</h3>
      <div class="rail-frame">
        <RightRail
          headings={[{ level: 1, text: 'Only h1', id: 'only-h1' }]}
          linkedFrom={sampleBacklinks.slice(0, 1)}
          currentSpaceKey="eng"
        />
      </div>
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

  h2 {
    margin: 0;
    font-size: var(--t-h2);
    line-height: var(--t-h2-lh);
    letter-spacing: var(--t-h2-ls);
    font-weight: 600;
  }

  h3 {
    margin: 0 0 var(--s-2);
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

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
    gap: var(--s-4);
    align-items: start;
  }

  .rail-frame {
    width: var(--rail-w);
    max-width: 100%;
    padding: var(--s-4);
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--r-2);
  }
</style>
