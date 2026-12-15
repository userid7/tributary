<script>
  import Button from '../../ui/Button.svelte'
  import ConfirmDialog from '../../ui/ConfirmDialog.svelte'
  import EmptyState from '../../ui/EmptyState.svelte'
  import ErrorState from '../../ui/ErrorState.svelte'
  import Loading from '../../ui/Loading.svelte'
  import DeletePageDialog from '../../parts/DeletePageDialog.svelte'
  import TrashList from '../../parts/TrashList.svelte'
  import { pushToast } from '../../ui/toast.svelte.js'
  import { trash as t } from '../../app/strings/trash.js'

  const now = Math.floor(Date.now() / 1000)

  // Sample content, not real people.
  const sampleTree = [
    { id: 1, parent_id: null, title: 'Engineering Handbook' },
    { id: 2, parent_id: 1, title: 'Deployment Checklist' },
    { id: 3, parent_id: 2, title: 'Rollback Steps' },
    { id: 4, parent_id: 1, title: 'Incident Notes' },
  ]

  const sampleTrash = [
    {
      id: 11,
      title: 'Legacy Runbook (sample)',
      deleted_by: 'Alex (sample)',
      deleted_at: now - 3600,
      child_count: 2,
    },
    {
      id: 12,
      title: 'Draft Notes (sample)',
      deleted_by: null,
      deleted_at: now - 86400,
      child_count: 0,
    },
  ]

  let leafOpen = $state(false)
  let subtreeOpen = $state(false)
  let failOpen = $state(false)
  let purgeOpen = $state(false)
  let purgeTarget = $state(null)

  function askPurge(row) {
    purgeTarget = row
    purgeOpen = true
  }
</script>

<section class="panel">
  <h2>Page trash</h2>
  <p class="note">
    Move to trash confirmation (with child count) and Space settings Trash tab states: populated table, restore conflict alert, purge confirm, empty, loading, and error. Sample content.
  </p>

  <div class="group">
    <h3>DeletePageDialog states</h3>
    <div class="row">
      <Button variant="destructive" onclick={() => (leafOpen = true)}>Move leaf page to trash</Button>
      <Button variant="destructive" onclick={() => (subtreeOpen = true)}>Move subtree (3 children) to trash</Button>
      <Button variant="secondary" onclick={() => (failOpen = true)}>Move to trash (server error)</Button>
    </div>
    <DeletePageDialog
      bind:open={leafOpen}
      page={{ id: 4, title: 'Incident Notes' }}
      pages={sampleTree}
      ondelete={async () => ({ ok: true })}
    />
    <DeletePageDialog
      bind:open={subtreeOpen}
      page={{ id: 1, title: 'Engineering Handbook' }}
      pages={sampleTree}
      ondelete={async () => ({ ok: true })}
    />
    <DeletePageDialog
      bind:open={failOpen}
      page={{ id: 2, title: 'Deployment Checklist' }}
      pages={sampleTree}
      ondelete={async () => ({ ok: false, status: 500, code: 'http_error', message: 'offline' })}
    />
  </div>

  <div class="group">
    <h3>TrashList, populated (interactive Purge confirm)</h3>
    <TrashList
      pages={sampleTrash}
      onrestore={(row) => pushToast({ message: t.restored(row.title) })}
      onpurge={askPurge}
    />
    <ConfirmDialog
      bind:open={purgeOpen}
      title={t.purgeTitle}
      message={purgeTarget ? t.purgeMessage(purgeTarget.title, purgeTarget.child_count) : ''}
      confirmLabel={t.purgeConfirm}
      cancelLabel={t.purgeCancel}
      onConfirm={() => pushToast({ message: t.purged(purgeTarget?.title ?? '') })}
    />
  </div>

  <div class="group">
    <h3>TrashList, restore collision alert</h3>
    <TrashList
      pages={sampleTrash.slice(0, 1)}
      alert={{
        title: t.restoreFailTitle,
        message: 'A page with this title already exists in this space.',
      }}
      onrestore={() => {}}
      onpurge={askPurge}
    />
  </div>

  <div class="grid">
    <div class="group">
      <h3>Empty</h3>
      <EmptyState title={t.emptyTitle} cause={t.empty} />
    </div>
    <div class="group">
      <h3>Loading (delayed 300 ms in live panel)</h3>
      <Loading variant="rows" delay={0} label={t.loading} />
    </div>
    <div class="group">
      <h3>Error</h3>
      <ErrorState
        title={t.errorTitle}
        cause={t.error}
        action={{ label: t.retry, onclick: () => pushToast({ message: 'Retrying trash load.' }) }}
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
    grid-template-columns: repeat(auto-fit, minmax(240px, 1fr));
    gap: var(--s-4);
  }
</style>
