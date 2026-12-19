<script>
  import { tick } from 'svelte'
  import Header from '../parts/Header.svelte'
  import SpaceTree from '../parts/SpaceTree.svelte'
  import Breadcrumbs from '../parts/Breadcrumbs.svelte'
  import ActorLine from '../parts/ActorLine.svelte'
  import EmptyState from '../ui/EmptyState.svelte'
  import Button from '../ui/Button.svelte'
  import Loading from '../ui/Loading.svelte'
  import { api } from '../app/api.js'
  import { go, route, scrollToHash } from '../app/router.svelte.js'
  import { session, logOut } from '../app/session.svelte.js'
  import { treeState, refreshTree } from '../app/spaceTree.svelte.js'
  import { toggleTheme, theme } from '../app/theme.svelte.js'
  import { bar } from '../app/strings/bar.js'
  import { space as sp } from '../app/strings/spaces.js'
  import { pageView as t, actor, content as c } from '../app/strings/pages.js'

  let { params } = $props()

  let status = $state('loading')
  let page = $state(null)
  let PageContent = $state(null)
  let RightRail = $state(null)
  let MoveDialog = $state(null)
  let moveOpen = $state(false)
  let DeleteDialog = $state(null)
  let deleteOpen = $state(false)
  let linkingId = $state(null)
  let linkError = $state('')
  let AttachmentsPanel = $state(null)
  let PageComments = $state(null)
  let fileInput = $state(null)
  let pageDragActive = $state(false)
  let pendingFiles = $state([])
  let dragDepth = 0

  // The URL is `/s/:key/p/:id-:slug`; only the id counts. A stale slug is replaced once the page loads.
  let id = $derived(Number.parseInt(params.page, 10))
  let base = $derived(`/s/${encodeURIComponent(params.key)}`)
  let pagePath = $derived(page ? `${base}/p/${page.id}-${page.slug}` : base)
  let canEdit = $derived(page?.role === 'admin' || page?.role === 'editor')
  let isSpaceAdmin = $derived(page?.role === 'admin')
  let tree = $derived(treeState(params.key))
  let showRail = $derived(
    Boolean(
      page &&
        ((page.headings ?? []).some((h) => h.level === 2 || h.level === 3) ||
          (page.linked_from ?? []).length > 0 ||
          (page.mentioned_in ?? []).length > 0 ||
          (page.attachments ?? []).length > 0 ||
          linkError),
    ),
  )
  let crumbs = $derived(
    page
      ? [
          { label: page.space_key, href: base },
          ...page.breadcrumbs.map((b) => ({ label: b.title, href: `${base}/p/${b.id}-${b.slug}` })),
          { label: page.title },
        ]
      : [],
  )

  async function load(key, pageId) {
    moveOpen = false
    deleteOpen = false
    linkingId = null
    linkError = ''
    pageDragActive = false
    pendingFiles = []
    dragDepth = 0
    if (!Number.isInteger(pageId)) {
      status = 'missing'
      return
    }
    status = 'loading'
    const res = await api.get(`/api/spaces/${encodeURIComponent(key)}/pages/${pageId}`)
    if (res.ok) {
      page = res.data.page
      status = 'ready'
      // Comments come after the text has rendered, so they never join the first load.
      if (!PageComments) import('../parts/PageComments.svelte').then((m) => (PageComments = m.default))
      if ((page.html.includes('<pre') || page.html.includes('class="mention"')) && !PageContent) {
        import('../parts/PageContent.svelte').then((m) => (PageContent = m.default))
      }
      const hasRail =
        (page.headings ?? []).some((h) => h.level === 2 || h.level === 3) ||
        (page.linked_from ?? []).length > 0 ||
        (page.mentioned_in ?? []).length > 0 ||
        (page.attachments ?? []).length > 0
      if (hasRail && !RightRail) {
        import('../parts/RightRail.svelte').then((m) => (RightRail = m.default))
      }
      if (((page.attachments ?? []).length > 0 || page.role === 'admin') && !AttachmentsPanel) {
        import('../parts/PageAttachmentsPanel.svelte').then((m) => (AttachmentsPanel = m.default))
      }
      const current = `${pageId}-${page.slug}`
      if (params.page !== current) {
        go(`${base}/p/${current}${location.search}${location.hash}`, { replace: true })
      }
      if (route.hash) {
        tick().then(() => scrollToHash(route.hash))
      }
    } else {
      status = res.status === 404 ? 'missing' : 'error'
    }
  }

  function openMove() {
    moveOpen = true
    if (!MoveDialog) {
      import('../parts/MoveDialog.svelte').then((m) => {
        MoveDialog = m.default
      })
    }
  }

  function openDelete() {
    deleteOpen = true
    if (!DeleteDialog) {
      import('../parts/DeletePageDialog.svelte').then((m) => {
        DeleteDialog = m.default
      })
    }
  }

  async function handleDelete() {
    const parent =
      page.parent_id && page.breadcrumbs?.length
        ? `${base}/p/${page.breadcrumbs[page.breadcrumbs.length - 1].id}-${page.breadcrumbs[page.breadcrumbs.length - 1].slug}`
        : base
    const res = await api.delete(`/api/spaces/${encodeURIComponent(params.key)}/pages/${page.id}`)
    if (res.ok) {
      await refreshTree(params.key)
      go(parent)
    }
    return res
  }

  async function handleMove(parentId, position) {
    const res = await api.post(
      `/api/spaces/${encodeURIComponent(params.key)}/pages/${page.id}/move`,
      { parent_id: parentId, position },
    )
    if (res.ok) {
      page = res.data.page
      await refreshTree(params.key)
    }
    return res
  }

  async function handleLinkMention(mention) {
    if (!page || linkingId !== null) return
    linkingId = mention.id
    linkError = ''
    const [{ rail: rt }, { pushToast }] = await Promise.all([
      import('../app/strings/rail.js'),
      import('../ui/toast.svelte.js'),
    ])
    try {
      const currentRes = await api.get(
        `/api/spaces/${encodeURIComponent(mention.space_key)}/pages/${mention.id}`,
      )
      if (!currentRes.ok) {
        linkError =
          currentRes.status === 403
            ? rt.linkForbidden
            : currentRes.status === 404
              ? rt.linkNotFound
              : rt.linkError
        return
      }
      const res = await api.post(
        `/api/spaces/${encodeURIComponent(mention.space_key)}/pages/${mention.id}/link-mention`,
        { target_id: page.id, base_version: currentRes.data.page.version },
      )
      if (res.ok) {
        pushToast({ message: rt.linkedToast(mention.title) })
        const refreshed = await api.get(
          `/api/spaces/${encodeURIComponent(params.key)}/pages/${page.id}`,
        )
        if (refreshed.ok) {
          page = refreshed.data.page
        }
      } else if (res.status === 409) {
        pushToast({
          message: rt.linkConflict,
          action: { label: rt.reload, onclick: () => load(params.key, id) },
        })
      } else if (res.status === 403) {
        linkError = rt.linkForbidden
      } else if (res.status === 404 || res.status === 422) {
        linkError = res.message || rt.linkNotFound
      } else {
        linkError = rt.linkError
      }
    } finally {
      linkingId = null
    }
  }

  function loadAttachments() {
    if (!AttachmentsPanel) {
      import('../parts/PageAttachmentsPanel.svelte').then((m) => (AttachmentsPanel = m.default))
    }
  }

  function queueFiles(files) {
    if (!canEdit || !page || !files?.length) return
    loadAttachments()
    pendingFiles = [...pendingFiles, ...files]
  }

  function pickFiles() {
    if (!canEdit) return
    loadAttachments()
    fileInput?.click()
  }

  function handleFilePick(event) {
    const files = Array.from(event.currentTarget?.files ?? [])
    if (event.currentTarget) event.currentTarget.value = ''
    if (files.length > 0) queueFiles(files)
  }

  function updatePageAttachments(next) {
    if (!page) return
    page = { ...page, attachments: next }
    if (next.length > 0 && !RightRail) {
      import('../parts/RightRail.svelte').then((m) => (RightRail = m.default))
    }
  }

  // A file attached from a comment box joins the page's list, and the section appears if it was hidden.
  function attachedByComment(att) {
    if (page.attachments?.some((a) => a.id === att.id)) return
    loadAttachments()
    updatePageAttachments([att, ...(page.attachments ?? [])])
  }

  $effect(() => {
    load(params.key, id)
  })

  $effect(() => {
    if (status !== 'ready' || !canEdit) return
    const hasFiles = (e) => {
      const dt = e.dataTransfer
      if (!dt) return false
      return (dt.files && dt.files.length > 0) || Array.from(dt.types ?? []).includes('Files')
    }
    const onEnter = (e) => {
      if (!hasFiles(e)) return
      e.preventDefault()
      dragDepth += 1
      pageDragActive = true
      loadAttachments()
    }
    const onOver = (e) => {
      if (!hasFiles(e)) return
      e.preventDefault()
      if (e.dataTransfer) e.dataTransfer.dropEffect = 'copy'
      pageDragActive = true
    }
    const onLeave = (e) => {
      if (!hasFiles(e) && !pageDragActive) return
      dragDepth = Math.max(0, dragDepth - 1)
      if (dragDepth === 0) pageDragActive = false
    }
    const onDrop = (e) => {
      const files = Array.from(e.dataTransfer?.files ?? [])
      if (!hasFiles(e) && files.length === 0) return
      dragDepth = 0
      pageDragActive = false
      if (e.defaultPrevented) return
      e.preventDefault()
      if (files.length > 0) queueFiles(files)
    }
    window.addEventListener('dragenter', onEnter)
    window.addEventListener('dragover', onOver)
    window.addEventListener('dragleave', onLeave)
    window.addEventListener('drop', onDrop)
    return () => {
      window.removeEventListener('dragenter', onEnter)
      window.removeEventListener('dragover', onOver)
      window.removeEventListener('dragleave', onLeave)
      window.removeEventListener('drop', onDrop)
    }
  })
</script>

<Header
  name={session.user?.display_name}
  profileHref="/profile"
  adminHref={session.user?.is_site_admin ? '/admin/users' : undefined}
  adminLabel={bar.admin}
  logoutLabel={sp.logout}
  onlogout={logOut}
  ontheme={toggleTheme}
  themeLabel={theme.current === 'dark' ? bar.toLight : bar.toDark}
/>
<div class="space-shell">
  {#if status !== 'missing'}
    <SpaceTree key={params.key} currentId={Number.isInteger(id) ? id : undefined} {canEdit} />
  {/if}
  <main class="main">
  {#if status === 'loading'}
    <Loading variant="rows" label={t.loading} />
  {:else if status === 'missing'}
    <EmptyState title={t.notFoundTitle} cause={t.notFound} action={{ label: t.backToSpace, href: base }} />
  {:else if status === 'error'}
    {#await import('../ui/ErrorState.svelte') then { default: ErrorState }}
      <ErrorState title={t.errorTitle} cause={t.error} action={{ label: t.retry, onclick: () => load(params.key, id) }} />
    {/await}
  {:else}
    <div class="page-layout" data-has-rail={showRail ? 'true' : undefined}>
      <article class="page">
        <Breadcrumbs items={crumbs} label={t.breadcrumbs} />
        <div class="title-row">
          <h1 class="title">{page.title}</h1>
          <div class="title-actions">
            {#if canEdit}
              <Button variant="ghost" onclick={pickFiles}>
                <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="square" stroke-linejoin="miter" aria-hidden="true">
                  <path d="M13.5 7 L8 12.5 A3.18 3.18 0 0 1 3.5 8 L9.5 2 A2.12 2.12 0 0 1 12.5 5 L6.5 11 A1.06 1.06 0 0 1 5 9.5 L10.5 4" />
                </svg>
                {t.attachFile}
              </Button>
            {/if}
            <Button variant="ghost" href={`${pagePath}/history`}>{t.history}</Button>
            {#if canEdit}
              <Button variant="ghost" onclick={openMove}>{t.moveTo}</Button>
              <Button href={`${base}/new?parent=${page.id}`}>{t.newPage}</Button>
              <Button variant="destructive" onclick={openDelete}>{t.moveToTrash}</Button>
              <Button variant="primary" href={`${pagePath}/edit`}>{t.edit}</Button>
            {/if}
          </div>
        </div>
        <ActorLine
          prefix={page.version === 1 ? actor.created : actor.edited}
          name={page.updated_by}
          via={page.updated_via ?? undefined}
          isMe={Boolean(session.user?.display_name && page.updated_by === session.user.display_name)}
          version={page.version}
          versionHref={`${pagePath}/diff?to=${page.version}`}
          at={page.updated_at}
        />
        {#if PageContent}
          <PageContent
            html={page.html}
            me={session.user?.username}
            copyLabel={c.copy}
            copiedLabel={c.copied}
            diagramLabel={c.diagram}
            openDiagramLabel={c.openDiagram}
            loadingDiagramLabel={c.loadingDiagram}
            diagramErrorTitle={c.diagramError}
            closeDialogLabel={c.close}
          />
        {:else}
          <div class="content">{@html page.html}</div>
        {/if}
        {#if canEdit}
          <input bind:this={fileInput} type="file" multiple class="sr-file" onchange={handleFilePick} aria-hidden="true" tabindex="-1" />
        {/if}
        {#if AttachmentsPanel}
          <AttachmentsPanel
            spaceKey={params.key}
            pageId={page.id}
            pageTitle={page.title}
            files={page.attachments ?? []}
            canManage={canEdit}
            {isSpaceAdmin}
            maxUploadBytes={session.maxUploadBytes}
            bind:dragActive={pageDragActive}
            {pendingFiles}
            onconsumedpending={() => (pendingFiles = [])}
            onfileschange={updatePageAttachments}
          />
        {/if}
        {#if PageComments}
          <PageComments
            spaceKey={params.key}
            pageId={page.id}
            pageTitle={page.title}
            me={session.user}
            {isSpaceAdmin}
            {canEdit}
            maxUploadBytes={session.maxUploadBytes}
            hash={route.hash}
            onattached={attachedByComment}
          />
        {/if}
      </article>
      {#if showRail && RightRail}
        <div class="rail-slot">
          <RightRail
            headings={page.headings}
            linkedFrom={page.linked_from}
            mentionedIn={page.mentioned_in}
            attachments={page.attachments ?? []}
            currentSpaceKey={page.space_key}
            {canEdit}
            {linkingId}
            {linkError}
            onlinkmention={handleLinkMention}
          />
        </div>
      {/if}
    </div>
    {#if MoveDialog}
      <MoveDialog
        bind:open={moveOpen}
        spaceKey={params.key}
        {page}
        pages={tree.pages}
        treeStatus={tree.status}
        onretry={() => refreshTree(params.key)}
        onmove={handleMove}
      />
    {/if}
    {#if DeleteDialog}
      <DeleteDialog
        bind:open={deleteOpen}
        {page}
        pages={tree.pages}
        ondelete={handleDelete}
      />
    {/if}
  {/if}
  </main>
</div>

<style>
  .space-shell {
    display: flex;
    min-height: calc(100vh - var(--header-h));
  }

  .main {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
    padding: var(--main-pad-top) var(--main-pad-x);
  }

  .page-layout {
    display: grid;
    grid-template-columns: minmax(0, var(--content-max));
    gap: var(--s-6);
    align-items: start;
  }

  .page-layout[data-has-rail='true'] {
    grid-template-columns: minmax(0, var(--content-max)) var(--rail-w);
    column-gap: var(--rail-gap);
  }

  .rail-slot {
    position: sticky;
    top: calc(var(--header-h) + var(--s-5));
    width: var(--rail-w);
  }

  .page {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
    max-width: var(--content-max);
  }

  .title-row {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--s-3);
  }

  .title-actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-2);
  }

  .sr-file {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }

  .title {
    margin: 0;
    font-size: var(--t-h2);
    line-height: var(--t-h2-lh);
    letter-spacing: var(--t-h2-ls);
    font-weight: 700;
    overflow-wrap: anywhere;
  }

  @media (max-width: 1179px) {
    .page-layout[data-has-rail='true'] {
      grid-template-columns: minmax(0, var(--content-max));
      row-gap: var(--s-6);
    }

    .rail-slot {
      position: static;
      width: auto;
    }
  }

  @media (max-width: 1023px) {
    .space-shell {
      flex-direction: column;
    }
  }

  @media (max-width: 639px) {
    .main {
      padding-left: var(--main-pad-x-mobile);
      padding-right: var(--main-pad-x-mobile);
    }
  }
</style>
