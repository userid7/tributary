<script>
  import PageTree from '../../parts/PageTree.svelte'
  import { pushToast } from '../../ui/toast.svelte.js'

  const samplePages = [
    { id: 1, parent_id: null, title: 'Overview', slug: 'overview', position: 0 },
    { id: 2, parent_id: null, title: 'Guides', slug: 'guides', position: 1 },
    { id: 3, parent_id: 2, title: 'Local setup', slug: 'local-setup', position: 0 },
    { id: 4, parent_id: 2, title: 'Deployment', slug: 'deployment', position: 1 },
    { id: 5, parent_id: null, title: 'Release notes', slug: 'release-notes', position: 2 },
  ]

  const deepPages = [
    { id: 10, parent_id: null, title: 'Platform', slug: 'platform', position: 0 },
    { id: 11, parent_id: 10, title: 'Infrastructure', slug: 'infrastructure', position: 0 },
    { id: 12, parent_id: 11, title: 'Kubernetes', slug: 'kubernetes', position: 0 },
    { id: 13, parent_id: 12, title: 'Ingress', slug: 'ingress', position: 0 },
    { id: 14, parent_id: 13, title: 'TLS certificates', slug: 'tls-certificates', position: 0 },
    { id: 15, parent_id: 11, title: 'Database backups', slug: 'database-backups', position: 1 },
    { id: 16, parent_id: null, title: 'Onboarding', slug: 'onboarding', position: 1 },
  ]

  let collapsedExpanded = $state([])
  let expandedState = $state([2])
  let deepExpanded = $state([10, 11, 12, 13])
  let currentId = $state(14)
  let drawerOpen = $state(false)

  function previewSelect(item) {
    currentId = item.id
    pushToast({ message: `Opened "${item.label}".` })
  }
</script>

<section class="panel">
  <h2>PageTree</h2>
  <p class="note">
    Space page tree built on ui/Tree with stream lines, ancestor auto-expansion, keyboard navigation,
    300 ms delayed skeleton loading, error/empty states, and a mobile drawer. Sample content.
  </p>

  <div class="grid">
    <div class="group">
      <h3>Empty (editor)</h3>
      <div class="frame">
        <PageTree spaceKey="eng" pages={[]} status="ready" canEdit={true} />
      </div>
    </div>

    <div class="group">
      <h3>Empty (viewer)</h3>
      <div class="frame">
        <PageTree spaceKey="eng" pages={[]} status="ready" canEdit={false} />
      </div>
    </div>

    <div class="group">
      <h3>Loading (skeleton after 300 ms)</h3>
      <div class="frame">
        <PageTree spaceKey="eng" pages={[]} status="loading" />
      </div>
    </div>

    <div class="group">
      <h3>Error</h3>
      <div class="frame">
        <PageTree
          spaceKey="eng"
          pages={[]}
          status="error"
          onretry={() => pushToast({ message: 'Retrying page tree load.' })}
        />
      </div>
    </div>

    <div class="group">
      <h3>Collapsed</h3>
      <div class="frame">
        <PageTree
          spaceKey="eng"
          pages={samplePages}
          canEdit={true}
          bind:expanded={collapsedExpanded}
          onselect={previewSelect}
        />
      </div>
    </div>

    <div class="group">
      <h3>Expanded</h3>
      <div class="frame">
        <PageTree
          spaceKey="eng"
          pages={samplePages}
          canEdit={true}
          bind:expanded={expandedState}
          onselect={previewSelect}
        />
      </div>
    </div>

    <div class="group">
      <h3>Deep nesting (stream lines)</h3>
      <div class="frame">
        <PageTree
          spaceKey="eng"
          pages={deepPages}
          canEdit={true}
          bind:expanded={deepExpanded}
          onselect={previewSelect}
        />
      </div>
    </div>

    <div class="group">
      <h3>Current page (ancestors open)</h3>
      <div class="frame">
        <PageTree
          spaceKey="eng"
          pages={deepPages}
          currentId={currentId}
          canEdit={true}
          onselect={previewSelect}
        />
      </div>
    </div>
  </div>

  <div class="group">
    <h3>Space bar and drawer (phone and tablet)</h3>
    <p class="note">
      The space bar names the space. Press it to open the focus-trapped drawer (close button top right). Press Escape or choose a page to close and return focus.
    </p>
    <PageTree
      spaceKey="eng"
      pages={deepPages}
      currentId={currentId}
      canEdit={true}
      drawerOnly={true}
      bind:drawerOpen
      onselect={previewSelect}
    />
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

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(264px, 1fr));
    gap: var(--s-4);
  }

  .group {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
  }

  .frame {
    border: 1px solid var(--line);
    border-radius: var(--r-2);
    overflow: hidden;
  }
</style>
