<script>
  import { tick, untrack } from 'svelte'
  import CommentSection from './CommentSection.svelte'
  import { api } from '../app/api.js'
  import { route, scrollToHash } from '../app/router.svelte.js'
  import { session } from '../app/session.svelte.js'
  import { pushToast } from '../ui/toast.svelte.js'
  import { findPeople, namePeople, spaceNameOf } from '../app/mentions.js'
  import { inline } from '../app/inlineSelection.svelte.js'
  import { comments as t, inline as it } from '../app/strings/comments.js'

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

  // Comments on selected text (DESIGN 5.24a). Its code (the Comment button, the marks) is its own part: it
  // loads at the first selection, or when the page has such comments. Until then only the listener below is here.
  let Inline = $state(null)
  let quote = $state(null) // the anchor the next top-level comment will carry
  let missing = $state(null) // ids of open comments whose text is no longer on the page (null: not checked yet)
  const loadInline = () => !Inline && import('./InlineComments.svelte').then((m) => (Inline = m.default))
  $effect(() => {
    if (Inline) return
    const on = () => getSelection()?.isCollapsed === false && loadInline()
    document.addEventListener('selectionchange', on)
    return () => document.removeEventListener('selectionchange', on)
  })
  let marked = $derived(
    threads.filter((th) => th.anchor && !th.deleted && !th.resolved_at).map((th) => ({ id: th.id, anchor: th.anchor })),
  )
  $effect(() => {
    if (marked.length > 0) loadInline()
  })
  let seenCompose = inline.compose
  $effect(() => {
    const n = inline.compose
    if (n === seenCompose) return
    seenCompose = n
    untrack(() => {
      if (inline.anchor) quote = { ...inline.anchor }
    })
    getSelection()?.removeAllRanges()
  })
  const quoteText = $derived(quote?.quote)

  async function openComment(id) {
    highlight = id
    await tick()
    const el = document.getElementById(`comment-${id}`)
    el?.scrollIntoView?.({ block: 'center' })
    el?.focus({ preventScroll: true })
  }

  function showInPage(id) {
    const mark = document.querySelector(`mark.inline-mark[data-comment="${id}"]`)
    mark?.scrollIntoView?.({ block: 'center' })
    mark?.focus({ preventScroll: true })
  }

  async function resolve(comment, resolved) {
    const res = await api.put(`${base}/${comment.id}/resolved`, { resolved })
    if (!res.ok) return { ok: false, message: resolved ? it.resolveFailed : it.reopenFailed }
    threads = threads.map((th) => (th.id === comment.id ? { ...th, resolved_at: res.data.comment.resolved_at } : th))
    pushToast({ message: resolved ? it.resolvedToast : it.reopenedToast })
    return { ok: true }
  }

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
    const body = parentId !== null ? { markdown, parent_id: parentId } : quote ? { markdown, anchor: quote } : { markdown }
    const res = await api.post(base, body)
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
    if (parentId === null) quote = null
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

{#if Inline}
  <Inline items={marked} html={page.html} onfound={(found) => (missing = new Set(marked.filter((m) => !found.has(m.id)).map((m) => m.id)))} onopen={openComment} />
{/if}
<CommentSection
  {status}
  {threads}
  {me}
  {isSpaceAdmin}
  {highlight}
  {attach}
  {people}
  {warning}
  quote={quoteText}
  onclearquote={() => (quote = null)}
  {missing}
  resolvable={canEdit}
  onshow={showInPage}
  onresolve={resolve}
  draftBase={String(pageId)}
  onpost={post}
  onsave={save}
  ondelete={remove}
  onretry={() => load()}
/>
