<script>
  import AuditFilters from '../../parts/AuditFilters.svelte'
  import AuditTable from '../../parts/AuditTable.svelte'
  import EmptyState from '../../ui/EmptyState.svelte'
  import ErrorState from '../../ui/ErrorState.svelte'
  import Loading from '../../ui/Loading.svelte'
  import { states as st } from '../../app/strings/audit.js'

  let action = $state('')
  let actor = $state('')
  let space = $state('')
  let from = $state('')
  let to = $state('')

  // Sample content for the Showcase only.
  const sampleSpaces = [
    { key: 'eng', name: 'Engineering' },
    { key: 'ops', name: 'Operations' },
  ]

  const sampleEvents = [
    {
      id: 5,
      at: 1734201000,
      action: 'comment.resolved',
      actor: { username: 'alex', display_name: 'Alex (sample)', via: 'Claude Code (this PC)' },
      space: { key: 'eng', name: 'Engineering' },
      target: { type: 'comment', id: 7, label: 'A long page title that wraps between its words, never inside them' },
      detail: {},
      ip: '2001:db8:85a3:8d3:1319:8a2e:370:7348',
    },
    {
      id: 4,
      at: 1734200000,
      action: 'space.role_changed',
      actor: { username: 'alex', display_name: 'Alex (sample)', via: 'web' },
      space: { key: 'eng', name: 'Engineering' },
      target: { type: 'space', id: 1, label: 'eng' },
      detail: { user: 'blake', before: 'viewer', after: 'editor' },
      ip: '198.51.100.7',
    },
    {
      id: 3,
      at: 1734199000,
      action: 'space.updated',
      actor: { username: 'alex', display_name: 'Alex (sample)', via: 'Claude Code', client: 'claude-code 2.1.4' },
      space: { key: 'eng', name: 'Engineering' },
      target: { type: 'space', id: 1, label: 'eng' },
      detail: {
        key: 'eng',
        before: { name: 'Eng', description: '' },
        after: { name: 'Engineering', description: 'How we build.' },
      },
      ip: '198.51.100.8',
    },
    {
      id: 2,
      at: 1734198000,
      action: 'user.created',
      actor: { username: null, display_name: 'Command line', via: 'cli' },
      space: null,
      target: { type: 'user', id: 2, label: 'blake' },
      detail: { username: 'blake', site_admin: false },
      ip: 'Local',
    },
    {
      id: 1,
      at: 1734197000,
      action: 'auth.login_failed',
      actor: { username: null, display_name: null, via: 'web' },
      space: null,
      target: null,
      detail: { username: 'nobody', reason: 'unknown_user' },
      ip: '203.0.113.50',
    },
  ]

  let hasFilters = $derived(Boolean(action || actor.trim() || space || from || to))
  function clear() {
    action = ''
    actor = ''
    space = ''
    from = ''
    to = ''
  }
</script>

<section class="panel">
  <h2>Audit log (DESIGN 5.20)</h2>
  <p class="note">Shared filter bar and expandable audit table for Site admin (with Space column) and Space settings (scoped to one space). Sample content.</p>

  <div class="group">
    <h3>Site admin filters and table</h3>
    <AuditFilters
      bind:action
      bind:actor
      bind:space
      bind:from
      bind:to
      spaces={sampleSpaces}
      showSpace={true}
      {hasFilters}
      onclear={clear}
    />
    <AuditTable events={sampleEvents} showSpace={true} />
  </div>

  <div class="group">
    <h3>Space settings table (no Space column)</h3>
    <AuditTable events={sampleEvents.slice(0, 3)} showSpace={false} />
  </div>

  <div class="group">
    <h3>States (empty, filtered empty, loading, error)</h3>
    <div class="states">
      <EmptyState title={st.emptyTitle} cause={st.empty} />
      <EmptyState title={st.emptyFilteredTitle} cause={st.emptyFiltered} action={{ label: st.clearFilters, onclick: clear }} />
      <Loading variant="rows" label={st.loading} delay={0} />
      <ErrorState title={st.errorTitle} cause={st.error} action={{ label: st.retry, onclick: () => {} }} />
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

  .states {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
  }
</style>
