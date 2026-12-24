<script>
  import AdminShell from '../parts/AdminShell.svelte'
  import ReadonlyField from '../ui/ReadonlyField.svelte'
  import DataTable from '../ui/DataTable.svelte'
  import EmptyState from '../ui/EmptyState.svelte'
  import ErrorState from '../ui/ErrorState.svelte'
  import Loading from '../ui/Loading.svelte'
  import Button from '../ui/Button.svelte'
  import Switch from '../ui/Switch.svelte'
  import FormAlert from '../ui/FormAlert.svelte'
  import { pushToast } from '../ui/toast.svelte.js'
  import { api } from '../app/api.js'
  import { session } from '../app/session.svelte.js'
  import { relativeTime, exactTime } from '../app/time.js'
  import { roles } from '../app/strings/spaces.js'
  import { userDetail as t } from '../app/strings/admin.js'

  let { params } = $props()

  const uid = $props.id()
  const ownGuardId = `own-guard-${uid}`

  let status = $state('loading')
  let detail = $state(null)
  let siteAdminChecked = $state(false)
  let busyAction = $state(null)
  let actionAlert = $state(undefined)
  let needConfirm = $state(false)
  let confirmKind = $state(null)
  let confirmOpen = $state(false)
  let needReveal = $state(false)
  let resetSecret = $state(null)
  let revealKind = $state('password')
  let resetRevealOpen = $state(false)

  let isSelf = $derived(
    Boolean(detail && session.user && detail.user.username === session.user.username),
  )

  const spaceColumns = [
    { key: 'name', label: t.spaceCol },
    { key: 'role', label: t.roleCol },
  ]

  const groupColumns = [{ key: 'name', label: t.groupCol }]

  async function load(username) {
    if (!session.user?.is_site_admin) return
    status = 'loading'
    actionAlert = undefined
    confirmOpen = false
    confirmKind = null
    resetSecret = null
    resetRevealOpen = false
    const res = await api.get(`/api/admin/users/${encodeURIComponent(username)}`)
    if (res.ok) {
      detail = res.data
      siteAdminChecked = res.data.user.is_site_admin
      status = 'ready'
    } else {
      status = res.status === 404 ? 'missing' : 'error'
    }
  }

  function openConfirm(kind) {
    actionAlert = undefined
    needConfirm = true
    confirmKind = kind
    confirmOpen = true
  }

  function onSiteAdminToggle(next) {
    if (!detail || isSelf || busyAction !== null) {
      siteAdminChecked = Boolean(detail?.user.is_site_admin)
      return
    }
    if (!next) {
      // Revert visual switch until the admin confirms revoking site admin access.
      siteAdminChecked = detail.user.is_site_admin
      openConfirm('revokeAdmin')
      return
    }
    applySiteAdmin(true)
  }

  async function applySiteAdmin(next) {
    if (!detail) return
    actionAlert = undefined
    busyAction = 'siteAdmin'
    const res = await api.put(
      `/api/admin/users/${encodeURIComponent(detail.user.username)}/site-admin`,
      { site_admin: next },
    )
    busyAction = null
    if (res.ok) {
      detail = { ...detail, user: res.data.user }
      siteAdminChecked = res.data.user.is_site_admin
      pushToast({
        message: next
          ? t.grantedAdminToast(res.data.user.display_name)
          : t.revokedAdminToast(res.data.user.display_name),
      })
    } else {
      siteAdminChecked = detail.user.is_site_admin
      actionAlert = {
        title: t.actionFailTitle,
        message: res.status === 422 ? res.message : t.actionFail,
      }
    }
  }

  // `kind` is 'reset' (a temporary password) or 'link' (a sign-in link); both are shown once.
  async function runSecret(kind) {
    if (!detail) return
    actionAlert = undefined
    busyAction = kind
    const res = await api.post(
      `/api/admin/users/${encodeURIComponent(detail.user.username)}/${kind === 'link' ? 'sign-in-link' : 'reset-password'}`,
    )
    busyAction = null
    if (res.ok) {
      detail = { ...detail, user: res.data.user }
      resetSecret = kind === 'link' ? res.data.link.url : res.data.temporary_password
      revealKind = kind === 'link' ? 'link' : 'password'
      needReveal = true
      resetRevealOpen = true
    } else {
      actionAlert = {
        title: t.actionFailTitle,
        message: res.status === 422 ? res.message : t.actionFail,
      }
    }
  }

  async function runDeactivate() {
    if (!detail) return
    actionAlert = undefined
    busyAction = 'deactivate'
    const res = await api.post(
      `/api/admin/users/${encodeURIComponent(detail.user.username)}/deactivate`,
    )
    busyAction = null
    if (res.ok) {
      detail = { ...detail, user: res.data.user }
      pushToast({ message: t.deactivatedToast(res.data.user.display_name) })
    } else {
      actionAlert = {
        title: t.actionFailTitle,
        message: res.status === 422 ? res.message : t.actionFail,
      }
    }
  }

  async function runReactivate() {
    if (!detail || busyAction !== null) return
    actionAlert = undefined
    busyAction = 'reactivate'
    const res = await api.post(
      `/api/admin/users/${encodeURIComponent(detail.user.username)}/reactivate`,
    )
    busyAction = null
    if (res.ok) {
      detail = { ...detail, user: res.data.user }
      pushToast({ message: t.reactivatedToast(res.data.user.display_name) })
    } else {
      actionAlert = {
        title: t.actionFailTitle,
        message: res.status === 422 ? res.message : t.actionFail,
      }
    }
  }

  function handleConfirm() {
    const kind = confirmKind
    confirmKind = null
    if (kind === 'reset') runSecret('reset')
    else if (kind === 'deactivate') runDeactivate()
    else if (kind === 'revokeAdmin') applySiteAdmin(false)
  }

  let confirmSpec = $derived.by(() => {
    if (!detail) return null
    const name = detail.user.display_name
    if (confirmKind === 'reset') {
      return {
        title: t.resetConfirmTitle,
        message: t.resetConfirmMessage(name),
        confirmLabel: t.resetConfirmAction,
      }
    }
    if (confirmKind === 'deactivate') {
      return {
        title: t.deactivateConfirmTitle,
        message: t.deactivateConfirmMessage(name),
        confirmLabel: t.deactivateConfirmAction,
      }
    }
    if (confirmKind === 'revokeAdmin') {
      return {
        title: t.revokeAdminTitle,
        message: t.revokeAdminMessage(name),
        confirmLabel: t.revokeAdminAction,
      }
    }
    return null
  })

  $effect(() => {
    if (!resetRevealOpen) {
      resetSecret = null
    }
  })

  $effect(() => {
    load(params.username)
  })
</script>

<AdminShell current="users">
  <div class="page">
    <a class="back" href="/admin/users">{t.back}</a>

    {#if status === 'loading'}
      <Loading variant="rows" label={t.loading} />
    {:else if status === 'missing'}
      <EmptyState
        title={t.notFoundTitle}
        cause={t.notFound}
        action={{ label: t.back, href: '/admin/users' }}
      />
    {:else if status === 'error'}
      <ErrorState
        title={t.errorTitle}
        cause={t.error}
        action={{ label: t.retry, onclick: () => load(params.username) }}
      />
    {:else if detail}
      <h1 class="heading">{detail.user.display_name}</h1>

      <section class="section" aria-labelledby="profile-heading">
        <h2 id="profile-heading" class="subheading">{t.profileHeading}</h2>
        <div class="fields">
          <ReadonlyField label={t.username} value={detail.user.username} hint={t.usernameHint} mono />
          <ReadonlyField label={t.displayName} value={detail.user.display_name} />
          <ReadonlyField label={t.email} value={detail.user.email || t.noEmail} />
          <ReadonlyField label={t.siteAdmin} value={detail.user.is_site_admin ? t.yes : t.no} />
          <ReadonlyField
            label={t.status}
            value={detail.user.status === 'active' ? t.statusActive : t.statusDeactivated}
          />
          <ReadonlyField
            label={t.lastLogin}
            value={detail.user.last_login_at ? relativeTime(detail.user.last_login_at) : t.neverLoggedIn}
            hint={detail.user.last_login_at ? exactTime(detail.user.last_login_at) : undefined}
          />
        </div>
      </section>

      <section class="section" aria-labelledby="actions-heading">
        <h2 id="actions-heading" class="subheading">{t.actionsHeading}</h2>
        {#if actionAlert}
          <FormAlert title={actionAlert.title} message={actionAlert.message} />
        {/if}
        <Switch
          label={t.siteAdminSwitch}
          bind:checked={siteAdminChecked}
          disabled={isSelf || busyAction !== null}
          describedBy={isSelf ? ownGuardId : undefined}
          onLabel={t.siteAdminOn}
          offLabel={t.siteAdminOff}
          onchange={onSiteAdminToggle}
        />
        <div class="action-row">
          <Button
            variant="secondary"
            loading={busyAction === 'reset'}
            disabled={busyAction !== null && busyAction !== 'reset'}
            onclick={() => openConfirm('reset')}
          >
            {busyAction === 'reset' ? t.resettingPassword : t.resetPassword}
          </Button>
          {#if detail.user.status === 'active'}
            <Button
              variant="secondary"
              loading={busyAction === 'link'}
              disabled={busyAction !== null && busyAction !== 'link'}
              onclick={() => runSecret('link')}
            >
              {busyAction === 'link' ? t.makingLink : t.makeLink}
            </Button>
            <Button
              variant="destructive"
              loading={busyAction === 'deactivate'}
              disabled={isSelf || (busyAction !== null && busyAction !== 'deactivate')}
              aria-describedby={isSelf ? ownGuardId : undefined}
              onclick={() => openConfirm('deactivate')}
            >
              {busyAction === 'deactivate' ? t.deactivating : t.deactivate}
            </Button>
          {:else}
            <Button
              variant="secondary"
              loading={busyAction === 'reactivate'}
              disabled={busyAction !== null && busyAction !== 'reactivate'}
              onclick={runReactivate}
            >
              {busyAction === 'reactivate' ? t.reactivating : t.reactivate}
            </Button>
          {/if}
        </div>
        {#if isSelf}
          <p id={ownGuardId} class="guard-note">{t.selfGuardNote}</p>
        {/if}
      </section>

      <section class="section" aria-labelledby="spaces-heading">
        <h2 id="spaces-heading" class="subheading">{t.spacesHeading}</h2>
        {#if detail.spaces.length === 0}
          <EmptyState cause={t.noSpaces} />
        {:else}
          <DataTable columns={spaceColumns} rows={detail.spaces} rowKey="key" label={t.spacesHeading}>
            {#snippet cell(row, col)}
              {#if col.key === 'name'}
                <a class="space-link" href={`/s/${encodeURIComponent(row.key)}`}>{row.name}</a>
                <span class="mono">{row.key}</span>
              {:else if col.key === 'role'}
                {roles[row.role] ?? row.role}
              {/if}
            {/snippet}
          </DataTable>
        {/if}
      </section>

      <section class="section" aria-labelledby="groups-heading">
        <h2 id="groups-heading" class="subheading">{t.groupsHeading}</h2>
        {#if detail.groups.length === 0}
          <EmptyState cause={t.noGroups} />
        {:else}
          <DataTable columns={groupColumns} rows={detail.groups} rowKey="id" label={t.groupsHeading}>
            {#snippet cell(row, col)}
              {#if col.key === 'name'}
                <a class="space-link" href={`/admin/groups/${row.id}`}>{row.name}</a>
              {/if}
            {/snippet}
          </DataTable>
        {/if}
      </section>
    {/if}
  </div>
</AdminShell>

{#if needConfirm}
  {#await import('../ui/ConfirmDialog.svelte') then { default: ConfirmDialog }}
    <ConfirmDialog
      bind:open={confirmOpen}
      title={confirmSpec?.title ?? ''}
      message={confirmSpec?.message ?? ''}
      confirmLabel={confirmSpec?.confirmLabel ?? ''}
      cancelLabel={t.cancel}
      onConfirm={handleConfirm}
    />
  {/await}
{/if}

{#if needReveal}
  {#await import('../parts/SecretDialog.svelte') then { default: SecretDialog }}
    <SecretDialog bind:open={resetRevealOpen} kind={revealKind} person={detail?.user} value={resetSecret} />
  {/await}
{/if}

<style>
  .page {
    display: flex;
    flex-direction: column;
    gap: var(--s-5);
    max-width: var(--content-max);
  }

  .back {
    align-self: flex-start;
    font-size: var(--t-ui);
    color: var(--action);
  }

  .heading {
    margin: 0;
    font-size: var(--t-h2);
    line-height: var(--t-h2-lh);
    letter-spacing: var(--t-h2-ls);
    font-weight: 600;
  }

  .section {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
  }

  .subheading {
    margin: 0;
    font-size: var(--t-h4);
    line-height: var(--t-h4-lh);
    font-weight: 600;
  }

  .fields {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
    gap: var(--s-4);
  }

  .space-link {
    font-weight: 600;
    text-decoration: none;
    margin-right: var(--s-2);
  }

  .space-link:hover {
    text-decoration: underline;
  }

  .mono {
    font-family: var(--font-mono);
    font-size: var(--t-small);
    color: var(--ink-muted);
  }

  .action-row {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-2);
  }

  .guard-note {
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
  }
</style>
