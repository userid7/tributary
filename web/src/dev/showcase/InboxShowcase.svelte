<script>
  import BellLink from '../../parts/BellLink.svelte'
  import NotificationItem from '../../parts/NotificationItem.svelte'
  import NotificationList from '../../parts/NotificationList.svelte'
  import UnreadBlock from '../../parts/UnreadBlock.svelte'
  import { groupByDay } from '../../app/inbox.js'

  const now = Math.floor(Date.now() / 1000)
  const page = (id, title) => ({ id, space_key: 'eng', title, slug: title.toLowerCase().replaceAll(' ', '-') })
  const rina = { username: 'rina', display_name: 'Rina Putri (sample)' }
  const base = { version: null, comment_id: null, via: null, read_at: null, edit_count: 1, from_version: null, others_count: 0, snippet: null, actor: rina, created_at: now - 600 }
  const rows = [
    { ...base, id: 1, kind: 'edit', page: page(7, 'Runbook'), version: 17, from_version: 12, edit_count: 5, others_count: 2 },
    { ...base, id: 2, kind: 'comment', page: page(8, 'Release checklist'), comment_id: 31, snippet: 'Can we move the freeze to Thursday?' },
    { ...base, id: 3, kind: 'reply', page: page(9, 'On-call rota'), comment_id: 32, snippet: 'Agreed, I will update the table.', via: 'Claude Code' },
    { ...base, id: 4, kind: 'mention', page: page(10, 'Planning'), comment_id: 33, snippet: '@you can you review this?', read_at: now },
    { ...base, id: 5, kind: 'mention', page: page(11, 'Draft'), version: 3, created_at: now - 90000 },
    { ...base, id: 6, kind: 'edit', page: page(12, 'Notes'), version: 4, created_at: now - 4 * 86400, read_at: now },
  ]
  const groups = groupByDay(rows, now)
</script>

<section class="panel">
  <h2>Bell, inbox and Home unread block (DESIGN 5.24)</h2>
  <p class="note">Sample content. The bell is a link, not a popover; the count refreshes on focus and navigation, never on a timer.</p>

  <div class="group">
    <h3>BellLink: nothing unread, 3 unread, 99+, on the Inbox</h3>
    <div class="row">
      <BellLink count={0} />
      <BellLink count={3} />
      <BellLink count={120} />
      <BellLink count={3} current />
    </div>
  </div>

  <div class="group">
    <h3>NotificationItem: unread, read, agent, compact</h3>
    <div class="box">
      <NotificationItem n={rows[0]} />
      <NotificationItem n={rows[3]} />
      <NotificationItem n={rows[2]} />
      <NotificationItem n={rows[1]} compact />
    </div>
  </div>

  <div class="group">
    <h3>NotificationList grouped by day</h3>
    <NotificationList {groups} />
  </div>

  <div class="group">
    <h3>UnreadBlock: ready, loading, error</h3>
    <UnreadBlock status="ready" items={rows.slice(0, 2)} count={2} />
    <UnreadBlock status="loading" />
    <UnreadBlock status="error" onretry={() => {}} />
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

  .row {
    display: flex;
    gap: var(--s-4);
  }

  .box {
    border: 1px solid var(--line);
    border-bottom: 0;
    border-radius: var(--r-2);
    overflow: hidden;
  }
</style>
