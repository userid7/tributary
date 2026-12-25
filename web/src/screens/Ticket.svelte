<script>
  import { setDetail } from '../app/titleDetail.svelte.js'
  import Header from '../parts/Header.svelte'
  import SpaceTree from '../parts/SpaceTree.svelte'
  import EmptyState from '../ui/EmptyState.svelte'
  import ErrorState from '../ui/ErrorState.svelte'
  import Loading from '../ui/Loading.svelte'
  import { api } from '../app/api.js'
  import { watchCreateKey, createTicket } from '../app/tickets.js'
  import { session, logOut } from '../app/session.svelte.js'
  import { toggleTheme, theme } from '../app/theme.svelte.js'
  import { bar } from '../app/strings/bar.js'
  import { space as sp } from '../app/strings/spaces.js'
  import { view as t } from '../app/strings/ticketScreen.js'

  let { params } = $props()

  let status = $state('loading') // loading, missing, error, ready
  let page = $state(null)
  let ticket = $state(null)
  let events = $state([])
  let statuses = $state([])
  let versions = $state(null) // null while loading, [] when it could not be read
  let comments = $state(null)
  let TicketHead = $state(null)
  let Fields = $state(null)
  let Subtasks = $state(null)
  let Links = $state(null)
  let Children = $state(null)
  let Activity = $state(null)
  let PageContent = $state(null)
  let PageComments = $state(null)
  let AttachmentsPanel = $state(null)
  let merge = $state(null)
  let CreateDialog = $state(null)
  let DeleteDialog = $state(null)
  let trashTicket = $state(null)
  let deleteOpen = $state(false)
  let createOpen = $state(false)
  let createParent = $state(undefined)
  let partial = $state(false) // versions or comments could not be read
  let c = $state(null) // the PageContent strings, loaded with it

  let enc = $derived(encodeURIComponent(params.key))
  let base = $derived(`/s/${enc}`)
  let api_ = $derived(`/api/spaces/${enc}`)
  let canEdit = $derived(page?.role === 'admin' || page?.role === 'editor')
  let activityItems = $derived(
    merge ? merge.mergeActivity({ events, versions: versions ?? [], comments: comments ?? [], pagePath: `${base}/p/${page.id}-${page.slug}` }) : [],
  )
  let activityStatus = $derived(!merge || versions === null || comments === null ? 'loading' : partial ? 'partial' : 'ready')

  function apply(data) {
    page = data.page
    ticket = data.ticket
    events = data.events
  }

  async function load(number) {
    status = 'loading'
    versions = comments = null
    const res = await api.get(`${api_}/tickets/${number}`)
    if (!res.ok) {
      status = res.status === 404 ? 'missing' : 'error'
      return
    }
    apply(res.data)
    status = 'ready'
    import('../parts/TicketHeader.svelte').then((m) => (TicketHead = m.default))
    import('../parts/TicketFields.svelte').then((m) => (Fields = m.default))
    import('../parts/TicketSubtasks.svelte').then((m) => (Subtasks = m.default))
    import('../parts/TicketLinks.svelte').then((m) => (Links = m.default))
    if (ticket.type === 'epic') import('../parts/EpicChildren.svelte').then((m) => (Children = m.default))
    import('../parts/PageComments.svelte').then((m) => (PageComments = m.default))
    if (page.html.includes('<pre') || page.html.includes('class="mention"'))
      Promise.all([import('../parts/PageContent.svelte'), import('../app/strings/pages.js')]).then(([m, s]) => {
        c = s.content
        PageContent = m.default
      })
    if ((page.attachments ?? []).length > 0)
      import('../parts/PageAttachmentsPanel.svelte').then((m) => (AttachmentsPanel = m.default))
    if (canEdit) loadStatuses()
    loadActivity()
  }

  async function loadStatuses() {
    const res = await api.get(`${api_}/ticket-statuses`)
    if (res.ok) statuses = res.data.statuses
  }

  async function loadActivity() {
    const [m] = await Promise.all([import('../app/ticketActivity.js'), import('../parts/TicketActivity.svelte').then((a) => (Activity = a.default))])
    merge = m
    const [v, cm] = await Promise.all([api.get(`${api_}/pages/${page.id}/versions`), api.get(`${api_}/pages/${page.id}/comments`)])
    partial = !v.ok || !cm.ok
    versions = v.ok ? v.data.versions : []
    comments = cm.ok ? (cm.data.comments ?? []) : []
  }

  // The fields answer with the whole ticket; a refusal shows the server's reason under the field.
  async function patchTicket(body) {
    const res = await api.patch(`${api_}/tickets/${ticket.number}`, body)
    if (res.ok) {
      apply(res.data)
      return { ok: true }
    }
    return { ok: false, message: res.status === 0 || res.status >= 500 ? (await import('../app/strings/ticketView.js')).fields.saveFailed : res.message }
  }

  // Links changed: show them at once, then read the ticket again for the activity line the change wrote.
  async function linksChanged(links) {
    ticket = { ...ticket, links }
    const res = await api.get(`${api_}/tickets/${ticket.number}`)
    if (res.ok) apply(res.data)
  }

  // `c` makes a ticket; Add sub-task makes one under this ticket.
  function openCreate(parent) {
    if (!canEdit || status !== 'ready') return
    createParent = parent
    createOpen = true
    if (!CreateDialog) import('../parts/CreateTicketDialog.svelte').then((m) => (CreateDialog = m.default))
  }

  // Move to trash asks first (the dialog), then the ticket goes and the list opens.
  function openDelete() {
    deleteOpen = true
    if (!DeleteDialog) {
      Promise.all([import('../parts/DeletePageDialog.svelte'), import('../app/ticketTrash.js')]).then(([d, m]) => {
        trashTicket = m.trashTicket
        DeleteDialog = d.default
      })
    }
  }

  function addAttachment(att) {
    if (!att || (page.attachments ?? []).some((a) => a.id === att.id)) return
    page = { ...page, attachments: [att, ...(page.attachments ?? [])] }
    if (!AttachmentsPanel) import('../parts/PageAttachmentsPanel.svelte').then((m) => (AttachmentsPanel = m.default))
  }

  $effect(() => {
    load(params.number)
  })

  $effect(() => watchCreateKey(() => openCreate(undefined)))

  // The tab title names the ticket.
  $effect(() => {
    if (ticket && page) setDetail(`${ticket.key} ${page.title}`)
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
    <SpaceTree key={params.key} currentId={page?.id} {canEdit} />
  {/if}
  <main class="main">
    {#if status === 'loading'}
      <Loading variant="rows" label={t.loading} />
    {:else if status === 'missing'}
      <EmptyState title={t.notFoundTitle} cause={t.notFound} action={{ label: t.backToTickets, href: `${base}/tickets` }} />
    {:else if status === 'error'}
      <ErrorState title={t.errorTitle} cause={t.error} action={{ label: t.retry, onclick: () => load(params.number) }} />
    {:else}
      <div class="layout ticket-view">
        <article class="ticket">
          {#if TicketHead}<TicketHead {ticket} {page} spaceKey={params.key} {canEdit} {statuses} onpatch={patchTicket} onwatch={(next) => Object.assign(page, next)} ontrash={openDelete} />{/if}
        </article>
        <aside class="side">
          {#if Fields}
            <Fields {ticket} spaceKey={params.key} {statuses} {canEdit} me={session.user?.username} onpatch={patchTicket} />
          {/if}
        </aside>
        <div class="body">
          {#if PageContent && c}
            <PageContent
              html={page.html}
              copyLabel={c.copy}
              copiedLabel={c.copied}
              diagramLabel={c.diagram}
              openDiagramLabel={c.openDiagram}
              loadingDiagramLabel={c.loadingDiagram}
              diagramErrorTitle={c.diagramError}
              closeDialogLabel={c.close}
            />
          {:else if page.html.trim()}
            <div class="content">{@html page.html}</div>
          {:else}
            <p class="muted">{t.noText}</p>
          {/if}
          <div class="related">
            {#if Subtasks && (ticket.type !== 'subtask')}
              <Subtasks subtasks={ticket.subtasks} spaceKey={params.key} canAdd={canEdit} onadd={() => openCreate({ key: ticket.key, title: page.title })} />
            {/if}
            {#if Children && ticket.type === 'epic'}<Children spaceKey={params.key} epicKey={ticket.key} />{/if}
            {#if Links}<Links links={ticket.links} spaceKey={params.key} {ticket} {canEdit} onchange={linksChanged} />{/if}
          </div>
          {#if AttachmentsPanel}
            <AttachmentsPanel
              spaceKey={params.key}
              pageId={page.id}
              pageTitle={page.title}
              files={page.attachments ?? []}
              canManage={canEdit}
              isSpaceAdmin={page.role === 'admin'}
              maxUploadBytes={session.maxUploadBytes}
              onfileschange={(next) => (page = { ...page, attachments: next })}
            />
          {/if}
          {#if PageComments}<PageComments {page} onattached={addAttachment} />{/if}
          {#if Activity}<Activity items={activityItems} status={activityStatus} />{/if}
        </div>
      </div>
    {/if}
  </main>
</div>

{#if DeleteDialog && canEdit && page}
  <DeleteDialog bind:open={deleteOpen} {page} ticket={{ key: ticket.key, subtasks: ticket.subtasks.length }} ondelete={() => trashTicket(params.key, page, ticket)} />
{/if}

{#if CreateDialog && canEdit}
  <CreateDialog bind:open={createOpen} spaceKey={params.key} {statuses} me={session.user?.username} parent={createParent} oncreate={(body) => createTicket(params.key, body)} />
{/if}

<style>
  .space-shell {
    display: flex;
    min-height: calc(100vh - var(--header-h));
  }

  .main {
    flex: 1;
    min-width: 0;
    padding: var(--main-pad-top) var(--main-pad-x);
  }

  .layout {
    display: grid;
    grid-template-columns: minmax(0, var(--content-max)) var(--field-panel-w);
    grid-template-areas:
      'head side'
      'body side';
    grid-template-rows: auto 1fr;
    column-gap: var(--s-6);
    row-gap: var(--s-4);
    align-items: start;
  }

  .ticket {
    grid-area: head;
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
  }

  .side {
    grid-area: side;
  }

  .body {
    grid-area: body;
    display: flex;
    flex-direction: column;
    gap: var(--s-6);
    min-width: 0;
  }

  .related {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
  }

  /* The page's section gap, not the comments' own margin (DESIGN 7.1 S15). */
  .body :global(.comments) {
    margin-top: 0;
    padding-top: var(--s-6);
  }

  @media (min-width: 640px) {
    .body {
      gap: var(--s-7);
    }

    .body :global(.comments) {
      padding-top: var(--s-7);
    }
  }

  .muted {
    margin: 0;
    color: var(--ink-muted);
  }

  @media (max-width: 1023px) {
    .space-shell {
      flex-direction: column;
    }

    .layout {
      grid-template-columns: minmax(0, var(--content-max));
      grid-template-areas:
        'head'
        'side'
        'body';
      grid-template-rows: auto;
    }
  }

  @media (max-width: 639px) {
    .main {
      padding-left: var(--main-pad-x-mobile);
      padding-right: var(--main-pad-x-mobile);
    }
  }
</style>
