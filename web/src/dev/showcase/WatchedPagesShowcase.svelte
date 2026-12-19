<script>
  import WatchedPages from '../../parts/WatchedPages.svelte'

  const pages = [
    { id: 1, title: 'On-call rota', space_name: 'Operations (sample)', href: '/s/ops/p/1-on-call-rota' },
    { id: 2, title: 'Runbook', space_name: 'Engineering (sample)', href: '/s/eng/p/2-runbook' },
  ]
</script>

<section class="panel">
  <h2>Watched pages (DESIGN 5.24)</h2>
  <p class="note">Sample content. Email settings are a later phase, so only this list is built.</p>
  <div class="group"><h3>Ready</h3><WatchedPages status="ready" {pages} onunwatch={() => {}} /></div>
  <div class="group"><h3>Empty</h3><WatchedPages status="ready" pages={[]} /></div>
  <div class="group"><h3>Loading</h3><WatchedPages status="loading" /></div>
  <div class="group"><h3>Error</h3><WatchedPages status="error" onretry={() => {}} /></div>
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
    max-width: var(--content-max);
  }
</style>
