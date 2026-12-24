<script>
  import AttachmentSection from './AttachmentSection.svelte'
  import AgentMarker from './AgentMarker.svelte'
  import { session } from '../app/session.svelte.js'
  import { api } from '../app/api.js'
  import { bytesToMaxMb, uploaderName } from '../app/attachments.js'
  import {
    enqueueFiles,
    uploadsFor,
    onUploaded,
    cancelUpload,
    retryUpload,
    dismissUpload,
  } from '../app/uploads.svelte.js'
  import { attachments as t } from '../app/strings/attachments.js'
  import { pushToast } from '../ui/toast.svelte.js'

  let {
    spaceKey,
    pageId,
    pageTitle = '',
    files = [],
    canManage = false,
    isSpaceAdmin = false,
    maxUploadBytes = 25 * 1024 * 1024,
    dragActive = $bindable(false),
    pendingFiles = [],
    onconsumedpending = undefined,
    onfileschange = undefined,
  } = $props()

  let ImagePreviewDialog = $state(null)
  let previewFile = $state(null)
  let previewOpen = $state(false)
  let confirming = $state(null)
  let trashingId = $state(null)
  let trashError = $state('')
  let trashedOpen = $state(false)
  let trashedStatus = $state('idle')
  let trashedFiles = $state([])
  let restoring = $state(null)
  let restoreError = $state('')

  let maxMb = $derived(bytesToMaxMb(maxUploadBytes))
  let uploads = $derived(uploadsFor(spaceKey, pageId))

  function mergeAttachment(att) {
    if (!att) return
    if (files.some((a) => a.id === att.id)) return
    const next = [att, ...files].sort((a, b) => (b.created_at - a.created_at) || (b.id - a.id))
    onfileschange?.(next)
  }

  export function handleFiles(list) {
    if (!canManage || !list?.length) return
    enqueueFiles(spaceKey, pageId, list, {
      maxBytes: maxUploadBytes,
      onDone: (att) => pushToast({ message: t.attachedToast(att.filename) }),
    })
  }

  $effect(() => {
    spaceKey
    pageId
    previewOpen = false
    previewFile = null
    confirming = null
    trashingId = null
    trashError = ''
    trashedOpen = false
    trashedStatus = 'idle'
    trashedFiles = []
    restoring = null
    restoreError = ''
  })

  $effect(() => {
    return onUploaded(spaceKey, pageId, (att) => mergeAttachment(att))
  })

  $effect(() => {
    if (pendingFiles.length > 0) {
      const batch = pendingFiles
      onconsumedpending?.()
      handleFiles(batch)
    }
  })

  function handlePreview(file) {
    previewFile = file
    previewOpen = true
    if (!ImagePreviewDialog) {
      import('./ImagePreviewDialog.svelte').then((m) => (ImagePreviewDialog = m.default))
    }
  }

  async function loadTrashed() {
    if (!isSpaceAdmin) return
    trashedStatus = 'loading'
    const res = await api.get(
      `/api/spaces/${encodeURIComponent(spaceKey)}/pages/${pageId}/attachments?trashed=true`,
    )
    if (res.ok) {
      trashedFiles = res.data.attachments ?? []
      trashedStatus = 'ready'
    } else {
      trashedStatus = 'error'
    }
  }

  function handleToggleTrashed(nextOpen) {
    trashedOpen = nextOpen
    if (nextOpen && isSpaceAdmin) loadTrashed()
  }

  async function handleTrash(file) {
    if (!canManage || trashingId !== null) return
    trashingId = file.id
    trashError = ''
    const res = await api.delete(
      `/api/spaces/${encodeURIComponent(spaceKey)}/pages/${pageId}/attachments/${file.id}`,
    )
    trashingId = null
    if (res.ok) {
      onfileschange?.(files.filter((a) => a.id !== file.id))
      if (trashedOpen && isSpaceAdmin) loadTrashed()
      pushToast({
        message: t.trashedToast(file.filename),
        action: isSpaceAdmin ? { label: t.restore, onclick: () => handleRestore(file.id) } : undefined,
      })
    } else {
      trashError = t.trashError
    }
  }

  async function handleRestore(aid) {
    if (!isSpaceAdmin || restoring !== null) return
    restoring = aid
    restoreError = ''
    const res = await api.post(
      `/api/spaces/${encodeURIComponent(spaceKey)}/pages/${pageId}/attachments/${aid}/restore`,
      {},
    )
    restoring = null
    if (res.ok) {
      const restored = res.data
      trashedFiles = trashedFiles.filter((f) => f.id !== aid)
      mergeAttachment(restored)
      pushToast({ message: t.restoredToast(restored.filename) })
    } else {
      restoreError = t.restoreError
    }
  }
</script>

{#snippet marker(file)}
  <AgentMarker compact keyName={file.via} owner={uploaderName(file)} isMe={!!file.uploaded_by?.username && file.uploaded_by.username === session.user?.username} />
{/snippet}

<AttachmentSection
  {files}
  {uploads}
  {canManage}
  {isSpaceAdmin}
  {maxMb}
  {pageTitle}
  bind:confirming
  {trashingId}
  {trashError}
  bind:trashedOpen
  {trashedStatus}
  {trashedFiles}
  {restoring}
  {restoreError}
  bind:dragActive
  agentMarker={marker}
  onupload={handleFiles}
  onpreview={handlePreview}
  ontrash={handleTrash}
  ontoggletrashed={handleToggleTrashed}
  onrestore={handleRestore}
  onretrytrashed={loadTrashed}
  oncancel={cancelUpload}
  onretry={retryUpload}
  ondismiss={dismissUpload}
/>

{#if ImagePreviewDialog}
  <ImagePreviewDialog file={previewFile} bind:open={previewOpen} agentMarker={marker} />
{/if}
