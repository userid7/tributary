<script>
  import { tick } from 'svelte'
  import CommentSection from './CommentSection.svelte'
  import { api } from '../app/api.js'
  import { route, scrollToHash } from '../app/router.svelte.js'
  import { session } from '../app/session.svelte.js'
  import { pushToast } from '../ui/toast.svelte.js'
  import { findPeople, namePeople, spaceNameOf } from '../app/mentions.js'
  import { comments as t } from '../app/strings/comments.js'

  // Loads and saves a page's comments for CommentSection. The page view imports this after the
  // page text has rendered (DESIGN 5.24, FRONTEND 5.1).
  let { page, onattached = undefined } = $props()

  let spaceKey = $derived(page.space_key)
  let pageId = $derived(page.id)
  let me = $derived(session.user)
  let isSpaceAdmin = $derived(page.role === 'admin')
  let canEdit = $derived(page.role === 'admin' || page.role === 'editor')
  let hash = $derived(route.hash)

  let status = $state('loading')
  let threads = $state([])
  let highlight = $state(null)
  let spaceName = $state('')
  let warning = $state(null) // { commentId, people } the server could not notify

  let base = $derived(`/api/spaces/${encodeURIComponent(spaceKey)}/pages/${pageId}/comments`)
  // Editors and admins attach files to the page from the box; viewers get no `attach`.
  let attach = $derived(
    canEdit ? { spaceKey, pageId, title: page.title, maxBytes: session.maxUploadBytes, onattached } : undefined,
  )
  // The @ picker's lookup; the space's name is fetched with the first one, for "Can't see <space>".
  async function search(query) {
    if (!spaceName) spaceName = await spaceNameOf(spaceKey)
    return findPeople(spaceKey, query, me?.username)
  }
  let people = $derived({ search, spaceName })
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
    const missing = res.data.mentions_without_access ?? []
    if (missing.length > 0) {
      const [name, named] = await Promise.all([spaceNameOf(spaceKey), namePeople(spaceKey, missing)])
      spaceName = name
      warning = { commentId: comment.id, people: named }
    } else {
      warning = null
    }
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
  {people}
  {warning}
  draftBase={String(pageId)}
  onpost={post}
  onsave={save}
  ondelete={remove}
  onretry={() => load()}
/>
