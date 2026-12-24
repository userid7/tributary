<script>
  import RecentChanges from '../../parts/RecentChanges.svelte'
  import SearchResult from '../../parts/SearchResult.svelte'

  // Sample content for the Showcase only (review2 n7: ticket rows outside the ticket screens).
  const now = Math.floor(Date.now() / 1000)
  const change = (over) => ({ page_id: 1, slug: 'x', title: 'x', space_key: 'eng', space_name: 'Engineering', version: 2, actor: 'Alex (sample)', via: null, at: now - 600, summary: '', ticket: null, ...over })
  const changes = [
    change({ page_id: 31, title: 'Login fails on Safari', ticket: { key: 'ENG-7', number: 7, type: 'bug' }, summary: 'Moved to In review' }),
    change({ page_id: 32, title: 'Sprint planning notes', slug: 'sprint-planning-notes' }),
    change({ page_id: 33, title: 'Add export to CSV', ticket: { key: 'ENG-12', number: 12, type: 'story' }, version: 1, at: now - 7200 }),
  ]
  const hit = (over) => ({
    id: 31,
    slug: 'x',
    title: 'Login fails on Safari',
    title_ranges: [{ start: 0, end: 5 }],
    space: { key: 'eng', name: 'Engineering' },
    snippet: { text: 'Users cannot sign in with Safari 17. Steps to reproduce below.', ranges: [{ start: 0, end: 5 }] },
    version: 3,
    updated_by: 'Alex (sample)',
    updated_via: null,
    updated_at: now - 3600,
    ticket: null,
    ...over,
  })
</script>

<section class="panel">
  <h2>Ticket rows in search and recent changes (DESIGN 5.22)</h2>
  <p class="note">
    A ticket shows its type icon and key before the title and links to the ticket screen; a page row has neither. Sample content.
  </p>

  <div class="group">
    <h3>Recent changes: a bug, a page and a story</h3>
    <RecentChanges {changes} nowSec={now} />
  </div>

  <div class="group">
    <h3>Search results: a ticket, then a page</h3>
    <ol class="list">
      <li><SearchResult result={hit({ ticket: { key: 'ENG-7', number: 7, type: 'bug' } })} createdPrefix="Created by" editedPrefix="Edited by" /></li>
      <li><SearchResult result={hit({ id: 40, title: 'Login flow', slug: 'login-flow', title_ranges: [{ start: 0, end: 5 }] })} createdPrefix="Created by" editedPrefix="Edited by" /></li>
    </ol>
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

  .list {
    list-style: none;
    margin: 0;
    padding: 0;
  }
</style>
