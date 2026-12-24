<script>
  import Button from '../../ui/Button.svelte'
  import QuickSwitcher from '../../parts/QuickSwitcher.svelte'
  import { go } from '../../app/router.svelte.js'
  import { pushToast } from '../../ui/toast.svelte.js'

  // Sample data, not real people or spaces.
  const sampleRecent = [
    {
      id: 12,
      space_key: 'eng',
      space_name: 'Engineering',
      title: 'Deploy Staging',
      slug: 'deploy-staging',
      parent_path: ['Guides', 'Releases'],
    },
    {
      id: 19,
      space_key: 'ops',
      space_name: 'Operations',
      title: 'Incident Checklist',
      slug: 'incident-checklist',
      parent_path: [],
    },
    {
      id: 24,
      space_key: 'eng',
      space_name: 'Engineering',
      title: 'Database Migrations',
      slug: 'database-migrations',
      parent_path: ['Architecture'],
    },
  ]

  const sampleMatches = [
    {
      id: 10,
      space_key: 'eng',
      space_name: 'Engineering',
      title: 'Deploy',
      slug: 'deploy',
      parent_path: [],
    },
    {
      id: 12,
      space_key: 'eng',
      space_name: 'Engineering',
      title: 'Deploy Staging',
      slug: 'deploy-staging',
      parent_path: ['Guides', 'Releases'],
    },
    {
      id: 31,
      space_key: 'ops',
      space_name: 'Operations',
      title: 'Rollback after deploy',
      slug: 'rollback-after-deploy',
      parent_path: ['Runbooks'],
    },
  ]

  const sampleTickets = [
    {
      id: 41,
      space_key: 'eng',
      space_name: 'Engineering',
      title: 'Deploy fails on staging',
      slug: 'deploy-fails-on-staging',
      parent_path: [],
      ticket: { key: 'ENG-80', number: 80, type: 'bug' },
    },
    sampleMatches[0],
  ]

  let interactiveOpen = $state(false)

  async function mockFetch(q) {
    if (!q) return { ok: true, data: { pages: sampleRecent } }
    const lower = q.toLowerCase()
    const hits = sampleMatches.filter((p) => p.title.toLowerCase().includes(lower))
    return { ok: true, data: { pages: hits } }
  }
</script>

<section class="panel">
  <h2>Quick switcher (Ctrl+K)</h2>
  <p class="note">
    Ctrl+K (Cmd+K on macOS) opens the quick switcher on every screen (DESIGN 5.12, 6): recent pages before typing, loading, title matches with space / parent path, no match, and error. Sample content.
  </p>

  <div class="group">
    <h3>Interactive dialog</h3>
    <div class="row">
      <Button
        variant="secondary"
        onclick={() => {
          interactiveOpen = true
        }}
      >
        Open quick switcher
      </Button>
      <Button
        variant="ghost"
        onclick={() => {
          pushToast({ message: `Current route: ${location.pathname}` })
          go('/_showcase')
        }}
      >
        Check route
      </Button>
    </div>
    <QuickSwitcher bind:open={interactiveOpen} fetcher={mockFetch} />
  </div>

  <div class="grid">
    <div class="group">
      <h3>Before typing (recent pages)</h3>
      <QuickSwitcher inline initialQuery="" initialStatus="ready" initialPages={sampleRecent} />
    </div>

    <div class="group">
      <h3>Before typing (empty)</h3>
      <QuickSwitcher inline initialQuery="" initialStatus="ready" initialPages={[]} />
    </div>

    <div class="group">
      <h3>Loading</h3>
      <QuickSwitcher inline initialQuery="deploy" initialStatus="loading" loadingDelay={0} />
    </div>

    <div class="group">
      <h3>Results</h3>
      <QuickSwitcher inline initialQuery="deploy" initialStatus="ready" initialPages={sampleMatches} />
    </div>

    <div class="group">
      <h3>Results with a ticket (icon and key before the title)</h3>
      <QuickSwitcher inline initialQuery="ENG-80" initialStatus="ready" initialPages={sampleTickets} />
    </div>

    <div class="group">
      <h3>No match</h3>
      <QuickSwitcher inline initialQuery="unicorn" initialStatus="ready" initialPages={[]} />
    </div>

    <div class="group">
      <h3>Error (query kept, retry action)</h3>
      <QuickSwitcher
        inline
        initialQuery="deploy"
        initialStatus="error"
        fetcher={async () => {
          pushToast({ message: 'Retrying quick switcher query.' })
          return { ok: false, status: 500, code: 'storage', message: 'offline' }
        }}
      />
    </div>
  </div>
</section>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
    padding: var(--s-5) 0;
    border-top: 1px solid var(--line);
  }

  h2,
  h3 {
    margin: 0;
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
    gap: var(--s-2);
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(300px, 1fr));
    gap: var(--s-4);
  }
</style>
