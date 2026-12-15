<script>
  import ConfirmDialog from '../ui/ConfirmDialog.svelte'
  import EmptyState from '../ui/EmptyState.svelte'
  import ErrorState from '../ui/ErrorState.svelte'
  import Loading from '../ui/Loading.svelte'
  import TrashList from './TrashList.svelte'
  import { pushToast } from '../ui/toast.svelte.js'
  import { api } from '../app/api.js'
  import { refreshTree } from '../app/spaceTree.svelte.js'
  import { trash as t } from '../app/strings/trash.js'

  let { spaceKey } = $props()

  let status = $state('loading')
  let pages = $state([])
  let restoringId = $state(null)
  let purging = $state(false)
  let alert = $state(undefined)
  let purgeOpen = $state(false)
  let purgeTarget = $state(null)
  let seq = 0

  async function load(key = spaceKey) {
    const id = ++seq
    status = 'loading'
    alert = undefined
    const res = await api.get(`/api/spaces/${encodeURIComponent(key)}/trash`)
    if (id !== seq) return
    if (res.ok) {
      pages = res.data.pages ?? []
      status = 'ready'
    } else {
      status = 'error'
    }
  }

  $effect(() => {
    load(spaceKey)
  })

  async function handleRestore(row) {
    if (restoringId !== null || purging) return
    alert = undefined
    restoringId = row.id
    const res = await api.post(
      `/api/spaces/${encodeURIComponent(spaceKey)}/trash/${row.id}/restore`,
      {},
    )
    restoringId = null
    if (res.ok) {
      pages = pages.filter((p) => p.id !== row.id)
      await refreshTree(spaceKey)
      pushToast({
        message: res.data?.restored_to_top_level
          ? t.restoredTopLevel(row.title)
          : t.restored(row.title),
      })
      return
    }
    alert = {
      title: t.restoreFailTitle,
      message: res.code === 'invalid' && res.message ? res.message : t.actionFail,
    }
  }

  function askPurge(row) {
    if (restoringId !== null || purging) return
    purgeTarget = row
    purgeOpen = true
  }

  async function confirmPurge() {
    const target = purgeTarget
    if (!target || purging) return
    alert = undefined
    purging = true
    const res = await api.delete(
      `/api/spaces/${encodeURIComponent(spaceKey)}/trash/${target.id}`,
    )
    purging = false
    if (res.ok) {
      pages = pages.filter((p) => p.id !== target.id)
      pushToast({ message: t.purged(target.title) })
      return
    }
    alert = {
      title: t.purgeFailTitle,
      message: res.code === 'invalid' && res.message ? res.message : t.actionFail,
    }
  }
</script>

{#if status === 'loading'}
  <Loading variant="rows" label={t.loading} />
{:else if status === 'error'}
  <ErrorState
    title={t.errorTitle}
    cause={t.error}
    action={{ label: t.retry, onclick: () => load(spaceKey) }}
  />
{:else if pages.length === 0}
  <EmptyState title={t.emptyTitle} cause={t.empty} />
{:else}
  <TrashList
    {pages}
    {restoringId}
    {purging}
    {alert}
    onrestore={handleRestore}
    onpurge={askPurge}
  />
{/if}

<ConfirmDialog
  bind:open={purgeOpen}
  title={t.purgeTitle}
  message={purgeTarget ? t.purgeMessage(purgeTarget.title, purgeTarget.child_count) : ''}
  confirmLabel={t.purgeConfirm}
  cancelLabel={t.purgeCancel}
  onConfirm={confirmPurge}
/>
