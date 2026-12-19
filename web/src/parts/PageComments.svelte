<script>
  import { tick } from 'svelte'
  import CommentSection from './CommentSection.svelte'
  import { api } from '../app/api.js'
  import { scrollToHash } from '../app/router.svelte.js'
  import { pushToast } from '../ui/toast.svelte.js'
  import { comments as t } from '../app/strings/comments.js'

  // Loads and saves a page's comments for CommentSection. The page view imports this after the
  // page text has rendered (DESIGN 5.24, FRONTEND 5.1).
  let {
    spaceKey,
    pageId,
    pageTitle = '',
    me = undefined,
    isSpaceAdmin = false,
    canEdit = false,
    maxUploadBytes = undefined,
    hash = '',
    onattached = undefined,
  } = $props()

  let status = $state('loading')
  let threads = $state([])
  let highlight = $state(null)

  let base = $derived(`/api/spaces/${encodeURIComponent(spaceKey)}/pages/${pageId}/comments`)
  // Editors and admins attach files to the page from the box; viewers get no `attach`.
  let attach = $derived(
    canEdit ? { spaceKey, pageId, title: pageTitle, maxBytes: maxUploadBytes, onattached } : undefined,
  )
  let hashId = $derived(/^#comment-(\d+)$/.test(hash) ? Number(hash.slice(9)) : null)

  async function load(quiet = false) {
    if (!quiet) status = 'loading'
    const res = await api.get(base)
    if (res.ok) {
      threads = res.data.comments ?? []
      status = 'ready'
    } else if (!quiet) {
      status = 'error'
    }
  }

  $effect(() => {
    spaceKey
    pageId
    load()
  })

  $effect(() => {
    if (hashId !== null) highlight = hashId
  })

  // The anchor target only exists once the list is drawn.
  $effect(() => {
    if (status === 'ready' && hashId !== null) tick().then(() => scrollToHash(hash))
  })

  const refusal = (res, fallback) =>
    res.status === 413 ? t.tooLong : res.status === 400 ? t.emptyError : res.status === 422 ? t.badParent : fallback

  async function post(parentId, markdown) {
    const res = await api.post(base, parentId === null ? { markdown } : { markdown, parent_id: parentId })
    if (!res.ok) return { ok: false, message: refusal(res, t.postFailed) }
    const comment = res.data.comment
    threads =
      parentId === null
        ? [...threads, { ...comment, replies: [] }]
        : threads.map((th) => (th.id === parentId ? { ...th, replies: [...(th.replies ?? []), comment] } : th))
    highlight = comment.id
    pushToast({ message: t.postedToast })
    return { ok: true }
  }

  async function save(comment, markdown) {
    const res = await api.patch(`${base}/${comment.id}`, { markdown })
    if (!res.ok) return { ok: false, message: refusal(res, t.saveFailed) }
    const next = res.data.comment
    threads = threads.map((th) =>
      th.id === next.id
        ? { ...th, ...next, replies: th.replies }
        : { ...th, replies: (th.replies ?? []).map((r) => (r.id === next.id ? { ...r, ...next } : r)) },
    )
    return { ok: true }
  }

  async function remove(comment) {
    const res = await api.delete(`${base}/${comment.id}`)
    if (!res.ok) return { ok: false, message: t.deleteFailed }
    pushToast({ message: t.deletedToast })
    await load(true) // a deleted comment with replies stays as "Comment deleted"; the server decides
    return { ok: true }
  }
</script>

<CommentSection
  {status}
  {threads}
  {me}
  {isSpaceAdmin}
  {highlight}
  {attach}
  onpost={post}
  onsave={save}
  ondelete={remove}
  onretry={() => load()}
/>
