<script>
  import Button from '../../ui/Button.svelte'
  import EmptyState from '../../ui/EmptyState.svelte'
  import ErrorState from '../../ui/ErrorState.svelte'
  import Loading from '../../ui/Loading.svelte'
  import DeleteSpaceDialog from '../../parts/DeleteSpaceDialog.svelte'
  import DeletedSpacesList from '../../parts/DeletedSpacesList.svelte'
  import { pushToast } from '../../ui/toast.svelte.js'
  import { deletedSpaces as t } from '../../app/strings/spaceTrash.js'

  const now = Math.floor(Date.now() / 1000)

  // Sample content, not real spaces or people.
  const sampleSpace = { key: 'eng', name: 'Engineering (sample)' }
  const sampleDeleted = [
    {
      key: 'eng',
      name: 'Engineering (sample)',
      deleted_by: 'Alex (sample)',
      deleted_at: now - 3600,
      page_count: 14,
    },
    {
      key: 'legacy-ops',
      name: 'Legacy Ops (sample)',
      deleted_by: null,
      deleted_at: now - 86400,
      page_count: 1,
    },
  ]

  let deleteOpen = $state(false)
  let deleteFailOpen = $state(false)
</script>

<section class="panel">
  <h2>Space delete and restore</h2>
  <p class="note">
    Space settings typed-confirm delete dialog and Site admin Deleted spaces table states: populated, restoring, restore error, empty, loading, and error. Sample content.
  </p>

  <div class="group">
    <h3>DeleteSpaceDialog (type key to confirm)</h3>
    <div class="row">
      <Button variant="destructive" onclick={() => (deleteOpen = true)}>Delete space</Button>
      <Button variant="secondary" onclick={() => (deleteFailOpen = true)}>Delete space (server error)</Button>
    </div>
    <DeleteSpaceDialog
      bind:open={deleteOpen}
      space={sampleSpace}
      ondelete={async () => ({ ok: true })}
    />
    <DeleteSpaceDialog
      bind:open={deleteFailOpen}
      space={sampleSpace}
      ondelete={async () => ({ ok: false, status: 500, code: 'storage', message: 'offline' })}
    />
  </div>

  <div class="group">
    <h3>DeletedSpacesList, populated</h3>
    <DeletedSpacesList
      spaces={sampleDeleted}
      onrestore={(row) => pushToast({ message: t.restoredToast(row.name) })}
    />
  </div>

  <div class="group">
    <h3>DeletedSpacesList, restore error alert</h3>
    <DeletedSpacesList
      spaces={sampleDeleted.slice(0, 1)}
      alert={{ title: t.restoreFailTitle, message: t.actionFail }}
      onrestore={() => {}}
    />
  </div>

  <div class="grid">
    <div class="group">
      <h3>Empty</h3>
      <EmptyState title={t.emptyTitle} cause={t.empty} />
    </div>
    <div class="group">
      <h3>Loading (delayed 300 ms in live screen)</h3>
      <Loading variant="rows" delay={0} label={t.loading} />
    </div>
    <div class="group">
      <h3>Error</h3>
      <ErrorState
        title={t.errorTitle}
        cause={t.error}
        action={{ label: t.retry, onclick: () => pushToast({ message: 'Retrying deleted spaces load.' }) }}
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
