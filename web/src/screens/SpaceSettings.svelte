<script>
  import ExportSpace from '../parts/ExportSpace.svelte'
  import Header from '../parts/Header.svelte'
  import SpaceDetails from '../parts/SpaceDetails.svelte'
  import Button from '../ui/Button.svelte'
  import EmptyState from '../ui/EmptyState.svelte'
  import ErrorState from '../ui/ErrorState.svelte'
  import Loading from '../ui/Loading.svelte'
  import Tabs from '../ui/Tabs.svelte'
  import { pushToast } from '../ui/toast.svelte.js'
  import { api } from '../app/api.js'
  import { go, route } from '../app/router.svelte.js'
  import { space as sp } from '../app/strings/spaces.js'
  import { settings as t, details as dt, danger as dg } from '../app/strings/settings.js'

  let { params } = $props()

  let status = $state('loading')
  let space = $state(null)
  let Members = $state(null)
  let Trash = $state(null)
  let Audit = $state(null)
  let Tickets = $state(null)
  let needDeleteDialog = $state(false)
  let deleteOpen = $state(false)

  const base = $derived(`/s/${encodeURIComponent(params.key)}/settings`)
  let isAdmin = $derived(space?.role === 'admin')
  let canEdit = $derived(isAdmin || space?.role === 'editor')
  let tab = $derived(
    isAdmin && route.path.endsWith('/members')
      ? 'members'
      : isAdmin && route.path.endsWith('/trash')
        ? 'trash'
        : isAdmin && route.path.endsWith('/audit')
          ? 'audit'
          : isAdmin && route.path.endsWith('/tickets')
            ? 'tickets'
            : 'details',
  )
  let items = $derived([
    { id: 'details', label: t.details, href: base },
    ...(isAdmin
      ? [
          { id: 'members', label: t.members, href: `${base}/members` },
          { id: 'trash', label: t.trash, href: `${base}/trash` },
          { id: 'audit', label: t.audit, href: `${base}/audit` },
          { id: 'tickets', label: t.tickets, href: `${base}/tickets` },
        ]
      : []),
  ])

  async function loadSpace(key) {
    const res = await api.get(`/api/spaces/${encodeURIComponent(key)}`)
    if (res.ok) {
      space = res.data.space
      status = 'ready'
    } else {
      status = res.status === 404 ? 'missing' : 'error'
    }
  }

  $effect(() => {
    status = 'loading'
    loadSpace(params.key)
  })

  // The members, trash and audit tabs (code and data) are only fetched for admins who open them.
  $effect(() => {
    if (tab === 'members' && !Members) import('../parts/SpaceMembersPanel.svelte').then((m) => (Members = m.default))
    if (tab === 'trash' && !Trash) import('../parts/SpaceTrashPanel.svelte').then((m) => (Trash = m.default))
    if (tab === 'audit' && !Audit) import('../parts/AuditLogPanel.svelte').then((m) => (Audit = m.default))
    if (tab === 'tickets' && !Tickets) import('../parts/TicketSettingsPanel.svelte').then((m) => (Tickets = m.default))
  })

  async function saveDetails(name, description) {
    const res = await api.patch(`/api/spaces/${encodeURIComponent(params.key)}`, { name, description })
    if (res.ok) {
      space = res.data.space
      pushToast({ message: dt.saved })
    }
    return res
  }

  // Called after every member change: you may just have lowered your own role.
  async function spaceChanged() {
    await loadSpace(params.key)
    const stillAdmin = space?.role === 'admin'
    if (!stillAdmin) go(base, { replace: true })
    return stillAdmin
  }

  function openDelete() {
    needDeleteDialog = true
    deleteOpen = true
  }

  async function deleteSpace() {
    return api.delete(`/api/spaces/${encodeURIComponent(space.key)}`)
  }
</script>

<Header profileHref="/profile" />
<div class="space-shell">
{#if status !== 'missing'}
  <!-- Lazy: the sidebar (DESIGN 7.1 D7) does not fit this screen's first load. The slot holds its width. -->
  {#await import('../parts/SpaceTree.svelte')}
    <div class="sidebar-slot"></div>
  {:then { default: SpaceTree }}
    <SpaceTree key={params.key} {canEdit} />
  {/await}
{/if}
<main class="main">
  {#if status === 'loading'}
    <Loading variant="rows" label={t.loading} />
  {:else if status === 'missing'}
    <a class="back" href="/">{sp.back}</a>
    <EmptyState title={sp.notFoundTitle} cause={sp.notFound} action={{ label: sp.home, href: '/' }} />
  {:else if status === 'error'}
    <ErrorState title={t.errorTitle} cause={t.error} action={{ label: t.retry, onclick: () => loadSpace(params.key) }} />
  {:else}
    <h1 class="title">{t.heading}</h1>
    <Tabs {items} current={tab} label={t.tabsLabel} />
    {#if tab === 'members'}
      {#if Members}
        <Members spaceKey={space.key} spaceName={space.name} onchanged={spaceChanged} />
      {:else}
        <Loading variant="rows" label={t.loading} />
      {/if}
    {:else if tab === 'trash'}
      {#if Trash}
        <Trash spaceKey={space.key} />
      {:else}
        <Loading variant="rows" label={t.loading} />
      {/if}
    {:else if tab === 'tickets'}
      {#if Tickets}
        <Tickets spaceKey={space.key} />
      {:else}
        <Loading variant="rows" label={t.loading} />
      {/if}
    {:else if tab === 'audit'}
      {#if Audit}
        <Audit endpoint={`/api/spaces/${encodeURIComponent(space.key)}/audit`} showSpace={false} />
      {:else}
        <Loading variant="rows" label={t.loading} />
      {/if}
    {:else}
      {#key space.name + space.description}
        <SpaceDetails {space} canEdit={isAdmin} onsave={saveDetails} />
      {/key}
      {#if isAdmin}
        <ExportSpace spaceKey={space.key} />
        <section class="danger" aria-labelledby="delete-space-heading">
          <h2 id="delete-space-heading" class="danger-heading">{dg.heading}</h2>
          <p class="danger-note">{dg.note}</p>
          <div class="danger-actions">
            <Button variant="destructive" onclick={openDelete}>{dg.action}</Button>
          </div>
        </section>
      {/if}
    {/if}
  {/if}
</main>
</div>

{#if needDeleteDialog && space}
  {#await import('../parts/DeleteSpaceDialog.svelte') then { default: DeleteSpaceDialog }}
    <DeleteSpaceDialog
      bind:open={deleteOpen}
      {space}
      ondelete={deleteSpace}
      ondeleted={() => go('/', { replace: true })}
    />
  {/await}
{/if}

<style>
  .space-shell {
    display: flex;
    min-height: calc(100vh - var(--header-h));
  }

  .sidebar-slot {
    width: var(--sidebar-w);
    flex-shrink: 0;
    background: var(--chrome);
    border-right: 1px solid var(--line);
  }

  .main {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
    padding: var(--main-pad-top) var(--main-pad-x);
  }

  .back {
    align-self: flex-start;
    font-size: var(--t-ui);
    color: var(--action);
  }

  .title {
    margin: 0;
    font-size: var(--t-title);
    line-height: var(--t-title-lh);
    letter-spacing: var(--t-title-ls);
    font-weight: 700;
  }

  .danger {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
    max-width: var(--content-max);
    margin-top: var(--s-4);
    padding-top: var(--s-5);
    border-top: 1px solid var(--line);
  }

  .danger-heading {
    margin: 0;
    font-size: var(--t-h4);
    line-height: var(--t-h4-lh);
    font-weight: 600;
  }

  .danger-note {
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
  }

  .danger-actions {
    display: flex;
  }

  @media (max-width: 1023px) {
    .space-shell {
      flex-direction: column;
    }

    .sidebar-slot {
      display: none;
    }
  }

  @media (max-width: 639px) {
    .title {
      font-size: var(--t-h2);
      line-height: var(--t-h2-lh);
      letter-spacing: var(--t-h2-ls);
    }

    .main {
      padding-left: var(--main-pad-x-mobile);
      padding-right: var(--main-pad-x-mobile);
    }
  }
</style>
