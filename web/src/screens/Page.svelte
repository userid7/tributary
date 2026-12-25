<script>
  import { setDetail } from '../app/titleDetail.svelte.js'
  import { tick } from 'svelte'
  import Header from '../parts/Header.svelte'
  import SpaceTree from '../parts/SpaceTree.svelte'
  import Breadcrumbs from '../parts/Breadcrumbs.svelte'
  import ActorLine from '../parts/ActorLine.svelte'
  import EmptyState from '../ui/EmptyState.svelte'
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
  // Watch and Attach file: fetched alongside the page data, so they are there when the title row renders.
  let PageActions = $state(null)
  import('../parts/PageActions.svelte').then((m) => (PageActions = m.default))
  let AttachmentsPanel = $state(null)
  let PageComments = $state(null)
  let pageDragActive = $state(false)
  let pendingFiles = $state([])

  // The URL is `/s/:key/p/:id-:slug`; only the id counts. A stale slug is replaced once the page loads.
  let id = $derived(Number.parseInt(params.page, 10))
  let base = $derived(`/s/${encodeURIComponent(params.key)}`)
  let pagePath = $derived(page ? `${base}/p/${page.id}-${page.slug}` : base)
  let canEdit = $derived(page?.role === 'admin' || page?.role === 'editor')
  let isSpaceAdmin = $derived(page?.role === 'admin')
  let tree = $derived(treeState(params.key))
  const railHas = (p) =>
    (p.headings ?? []).some((h) => h.level === 2 || h.level === 3) ||
    (p.linked_from ?? []).length > 0 ||
    (p.mentioned_in ?? []).length > 0 ||
    (p.watchers?.count ?? 0) > 0 ||
    (p.attachments ?? []).length > 0
  let showRail = $derived(Boolean(page && (railHas(page) || linkError)))
  let crumbs = $derived(
    page
      ? [
          { label: page.space_key, space: true, href: base },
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
    if (!Number.isInteger(pageId)) {
      status = 'missing'
      return
    }
    status = 'loading'
    const res = await api.get(`/api/spaces/${encodeURIComponent(key)}/pages/${pageId}`)
    if (res.ok && res.data.ticket) {
      // A ticket page opens as the ticket (links, search and [[ENG-42]] land here).
      go(`${base}/t/${res.data.ticket.number}${location.hash}`, { replace: true })
    } else if (res.ok) {
      page = res.data.page
      status = 'ready'
      // Comments come after the text has rendered, so they never join the first load.
      if (!PageComments) import('../parts/PageComments.svelte').then((m) => (PageComments = m.default))
      const makesPages = page.role === 'admin' || page.role === 'editor'
      if ((page.html.includes('<pre') || page.html.includes('task-list-item') || page.html.includes('class="mention"') || (makesPages && page.html.includes('wikilink-missing'))) && !PageContent) {
        import('../parts/PageContent.svelte').then((m) => (PageContent = m.default))
      }
      if (railHas(page) && !RightRail) {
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
    const key = params.key
    const { id, role } = page
    const back = pagePath
    const res = await api.delete(`/api/spaces/${encodeURIComponent(key)}/pages/${id}`)
    if (!res.ok) return res
    await refreshTree(key)
    go(parent)
    // Only a space admin can restore, so only they get Undo.
    const undo = async () => {
      const r = await api.post(`/api/spaces/${encodeURIComponent(key)}/trash/${id}/restore`)
      if (r.ok) {
        await refreshTree(key)
        go(back)
      }
      return r
    }
    return { ...res, undo: role === 'admin' ? undo : undefined }
  }

  // A tick on a task box saves that one line (DESIGN 5.5). The saving code loads on the first tick.
  async function tickTask(line, checked) {
    const next = await (await import('../app/taskToggle.js')).tickTask(params.key, page, line, checked, () => load(params.key, id))
    if (next) page = next
    return Boolean(next)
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



  function addAttachment(att) {
    if (!att || (page?.attachments ?? []).some((a) => a.id === att.id)) return
    updatePageAttachments([att, ...(page.attachments ?? [])])
    loadAttachments()
  }

  function updatePageAttachments(next) {
    if (!page) return
    page = { ...page, attachments: next }
    if (next.length > 0 && !RightRail) {
      import('../parts/RightRail.svelte').then((m) => (RightRail = m.default))
    }
  }

  $effect(() => {
    load(params.key, id)
  })

  $effect(() => {
    if (status !== 'ready' || !canEdit) return
    let stop
    let gone = false
    import('../app/pageDrop.js').then((m) => {
      if (gone) return
      stop = m.watchPageDrop({
        onactive: (on) => {
          pageDragActive = on
          if (on) loadAttachments()
        },
        onfiles: queueFiles,
      })
    })
    return () => {
      gone = true
      stop?.()
    }
  })

  // The tab title names the page.
  $effect(() => {
    if (page) setDetail(page.title)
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
            {#if PageActions}
              <PageActions
                {page}
                spaceKey={params.key}
                {canEdit}
                watchLabel={t.watch}
                watchingLabel={t.watching}
                attachLabel={t.attachFile}
                onwatch={(next) => Object.assign(page, next)}
                onattach={loadAttachments}
                onfiles={queueFiles}
                {pagePath}
                onmove={openMove}
                ondelete={openDelete}
              />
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
            copyLabel={c.copy}
            copiedLabel={c.copied}
            diagramLabel={c.diagram}
            openDiagramLabel={c.openDiagram}
            loadingDiagramLabel={c.loadingDiagram}
            diagramErrorTitle={c.diagramError}
            closeDialogLabel={c.close}
            createIn={canEdit ? params.key : undefined}
            createTitle={c.createPageLink}
            missingTitle={c.missingPage}
            ontoggle={canEdit ? tickTask : undefined}
          />
        {:else}
          <div class="content">{@html page.html}</div>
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
          <PageComments {page} onattached={addAttachment} />
        {/if}
      </article>
      {#if showRail && RightRail}
        <div class="rail-slot">
          <RightRail
            headings={page.headings}
            linkedFrom={page.linked_from}
            mentionedIn={page.mentioned_in}
            watchers={page.watchers}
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
    gap: var(--block-gap);
    padding: var(--page-top) var(--page-x);
  }

  .page-layout {
    display: grid;
    grid-template-columns: minmax(0, var(--content-max));
    gap: var(--section-gap);
    align-items: start;
  }

  .page-layout[data-has-rail='true'] {
    grid-template-columns: minmax(0, var(--content-max)) var(--rail-w);
    column-gap: var(--column-gap);
  }

  .rail-slot {
    position: sticky;
    top: calc(var(--header-h) + var(--s-5));
    width: var(--rail-w);
  }

  .page {
    display: flex;
    flex-direction: column;
    gap: var(--block-gap);
    max-width: var(--content-max);
  }

  .page > :global(nav) {
    margin-bottom: calc(var(--group-gap) - var(--block-gap));
  }

  /* Each starts a section: with the stack's block gap this makes one section gap above the divider. */
  .page > :global(.attachments-section),
  .page > :global(.comments) {
    margin-top: calc(var(--section-gap) - var(--block-gap));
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


  .title {
    margin: 0;
    font-size: var(--t-title);
    line-height: var(--t-title-lh);
    letter-spacing: var(--t-title-ls);
    font-weight: 700;
    overflow-wrap: anywhere;
  }

  /* Watch, More and Edit page stay beside the title; a long title wraps instead (DESIGN 7.1 D2). */
  @media (min-width: 800px) {
    .title-row {
      flex-wrap: nowrap;
    }

    .title {
      min-width: 0;
    }

    .title-actions {
      flex: none;
    }
  }

  @media (max-width: 1179px) {
    .page-layout[data-has-rail='true'] {
      grid-template-columns: minmax(0, var(--content-max));
      row-gap: var(--section-gap);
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
</style>
