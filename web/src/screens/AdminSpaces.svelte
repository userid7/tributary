<script>
  import AdminShell from '../parts/AdminShell.svelte'
  import DeletedSpacesList from '../parts/DeletedSpacesList.svelte'
  import EmptyState from '../ui/EmptyState.svelte'
  import ErrorState from '../ui/ErrorState.svelte'
  import Loading from '../ui/Loading.svelte'
  import { pushToast } from '../ui/toast.svelte.js'
  import { api } from '../app/api.js'
  import { session } from '../app/session.svelte.js'
  import { deletedSpaces as t } from '../app/strings/spaceTrash.js'

  let status = $state('loading')
  let spaces = $state([])
  let restoringKey = $state(null)
  let alert = $state(undefined)
  let seq = 0

  async function load() {
    if (!session.user?.is_site_admin) return
    const id = ++seq
    status = 'loading'
    alert = undefined
    const res = await api.get('/api/admin/spaces/deleted')
    if (id !== seq) return
    if (res.ok) {
      spaces = res.data.spaces ?? []
      status = 'ready'
    } else {
      status = 'error'
    }
  }

  async function handleRestore(row) {
    if (restoringKey !== null) return
    alert = undefined
    restoringKey = row.key
    const res = await api.post(`/api/admin/spaces/${encodeURIComponent(row.key)}/restore`, {})
    restoringKey = null
    if (res.ok) {
      spaces = spaces.filter((s) => s.key !== row.key)
      pushToast({ message: t.restoredToast(row.name) })
      return
    }
    alert = {
      title: t.restoreFailTitle,
      message: res.code === 'invalid' && res.message ? res.message : t.actionFail,
    }
  }

  load()
</script>

<AdminShell current="spaces">
  <div class="page">
    <div class="head">
      <h1 class="heading">{t.heading}</h1>
      <p class="note">{t.note}</p>
    </div>

    {#if status === 'loading'}
      <Loading variant="rows" label={t.loading} />
    {:else if status === 'error'}
      <ErrorState title={t.errorTitle} cause={t.error} action={{ label: t.retry, onclick: load }} />
    {:else if spaces.length === 0}
      <EmptyState title={t.emptyTitle} cause={t.empty} />
    {:else}
      <DeletedSpacesList {spaces} {restoringKey} {alert} onrestore={handleRestore} />
    {/if}
  </div>
</AdminShell>

<style>
  .page {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
    max-width: var(--content-max);
  }

  .head {
    display: flex;
    flex-direction: column;
    gap: var(--s-1);
  }

  .heading {
    margin: 0;
    font-size: var(--t-h2);
    line-height: var(--t-h2-lh);
    letter-spacing: var(--t-h2-ls);
    font-weight: 600;
  }

  .note {
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
  }
</style>
