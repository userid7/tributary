<script>
  import AdminShell from '../parts/AdminShell.svelte'
  import DataTable from '../ui/DataTable.svelte'
  import EmptyState from '../ui/EmptyState.svelte'
  import ErrorState from '../ui/ErrorState.svelte'
  import Input from '../ui/Input.svelte'
  import Loading from '../ui/Loading.svelte'
  import Button from '../ui/Button.svelte'
  import { pushToast } from '../ui/toast.svelte.js'
  import { api } from '../app/api.js'
  import { go } from '../app/router.svelte.js'
  import { session } from '../app/session.svelte.js'
  import { refocus } from '../app/focus.js'
  import { roles } from '../app/strings/spaces.js'
  import { groupDetail as t } from '../app/strings/groups.js'

  let { params } = $props()

  let status = $state('loading')
  let detail = $state(null)
  let nameInput = $state('')
  let nameError = $state(undefined)
  let renaming = $state(false)
  let confirmingMember = $state(undefined)
  let deleting = $state(false)
  let needConfirmDelete = $state(false)
  let confirmDeleteOpen = $state(false)
  let actionAlert = $state(undefined)
  let FormAlert = $state(null)
  let membersHeading = $state(null)

  const spaceColumns = [
    { key: 'name', label: t.spaceCol },
    { key: 'role', label: t.roleCol },
  ]

  const memberColumns = [
    { key: 'person', label: t.personCol },
    { key: 'status', label: t.statusCol },
    { key: 'actions', label: t.actionsCol, actions: true },
  ]

  async function showAlert(title, message) {
    FormAlert ??= (await import('../ui/FormAlert.svelte')).default
    actionAlert = { title, message }
  }

  // `quiet` keeps the screen (and focus) in place while re-reading after a change to it.
  async function load(id, quiet = false) {
    if (!session.user?.is_site_admin) return
    if (!quiet) status = 'loading'
    actionAlert = undefined
    nameError = undefined
    confirmingMember = undefined
    confirmDeleteOpen = false
    const res = await api.get(`/api/admin/groups/${encodeURIComponent(id)}`)
    if (res.ok) {
      detail = res.data
      nameInput = res.data.group.name
      status = 'ready'
    } else {
      status = res.status === 404 ? 'missing' : 'error'
    }
  }

  async function rename(event) {
    event.preventDefault()
    if (!detail || renaming) return
    actionAlert = undefined
    const n = nameInput.trim()
    nameError = !n ? t.renameMissing : n.length > 80 ? t.renameLong : undefined
    if (nameError) return
    renaming = true
    const form = event.target
    const res = await api.patch(`/api/admin/groups/${detail.group.id}`, { name: n })
    renaming = false
    refocus(() => form.querySelector('input'))
    if (res.ok) {
      detail = { ...detail, group: res.data.group }
      nameInput = res.data.group.name
      pushToast({ message: t.renamedToast(res.data.group.name) })
    } else if (res.status === 422) {
      nameError = res.message
    } else {
      await showAlert(t.renameFailTitle, t.fail)
    }
  }

  async function addMember(u) {
    actionAlert = undefined
    const res = await api.put(`/api/admin/groups/${detail.group.id}/members`, { username: u })
    if (res.ok) {
      pushToast({ message: t.addedMemberToast(u) })
      await load(detail.group.id, true)
      return { ok: true }
    }
    if (res.status !== 422) await showAlert(t.failTitle, t.fail)
    return { ok: false, message: res.status === 422 ? res.message : undefined }
  }

  async function removeMember(m) {
    if (!detail) return
    confirmingMember = undefined
    actionAlert = undefined
    const res = await api.delete(
      `/api/admin/groups/${detail.group.id}/members/${encodeURIComponent(m.username)}`,
    )
    if (res.ok) {
      pushToast({ message: t.removedMemberToast(m.display_name) })
      await load(detail.group.id, true)
      refocus(() => membersHeading)
    } else {
      await showAlert(t.failTitle, res.status === 422 ? res.message : t.fail)
    }
  }

  function openDelete() {
    actionAlert = undefined
    needConfirmDelete = true
    confirmDeleteOpen = true
  }

  async function deleteGroup() {
    if (!detail || deleting) return
    deleting = true
    const name = detail.group.name
    const res = await api.delete(`/api/admin/groups/${detail.group.id}`)
    deleting = false
    if (res.ok) {
      pushToast({ message: t.deletedToast(name) })
      go('/admin/groups', { replace: true })
    } else {
      await showAlert(t.failTitle, res.status === 422 ? res.message : t.fail)
    }
  }

  $effect(() => {
    load(params.id)
  })
</script>

<AdminShell current="groups">
  <div class="page">
    <a class="back" href="/admin/groups">{t.back}</a>

    {#if status === 'loading'}
      <Loading variant="rows" label={t.loading} />
    {:else if status === 'missing'}
      <EmptyState
        title={t.notFoundTitle}
        cause={t.notFound}
        action={{ label: t.back, href: '/admin/groups' }}
      />
    {:else if status === 'error'}
      <ErrorState
        title={t.errorTitle}
        cause={t.error}
        action={{ label: t.retry, onclick: () => load(params.id) }}
      />
    {:else if detail}
      <div class="head">
        <h1 class="heading">{detail.group.name}</h1>
        <p class="desc">{detail.group.description || t.noDescription}</p>
      </div>

      {#if actionAlert && FormAlert}
        <FormAlert title={actionAlert.title} message={actionAlert.message} />
      {/if}

      <section class="section" aria-labelledby="rename-heading">
        <h2 id="rename-heading" class="subheading">{t.renameHeading}</h2>
        <form class="inline-form" onsubmit={rename} novalidate>
          <Input
            label={t.renameLabel}
            name="group-name"
            autocomplete="off"
            bind:value={nameInput}
            error={nameError}
          />
          <Button type="submit" variant="secondary" loading={renaming}>
            {renaming ? t.renaming : t.renameButton}
          </Button>
        </form>
      </section>

      <section class="section" aria-labelledby="spaces-heading">
        <h2 id="spaces-heading" class="subheading">{t.spacesHeading}</h2>
        {#if detail.spaces.length === 0}
          <EmptyState cause={t.noSpaces} />
        {:else}
          <DataTable columns={spaceColumns} rows={detail.spaces} rowKey="key" label={t.spacesHeading}>
            {#snippet cell(row, col)}
              {#if col.key === 'name'}
                <a class="row-link" href={`/s/${encodeURIComponent(row.key)}`}>{row.name}</a>
                <span class="mono">{row.key}</span>
              {:else if col.key === 'role'}
                {roles[row.role] ?? row.role}
              {/if}
            {/snippet}
          </DataTable>
        {/if}
      </section>

      <section class="section" aria-labelledby="members-heading">
        <h2 id="members-heading" class="subheading" tabindex="-1" bind:this={membersHeading}>{t.membersHeading}</h2>
        {#if detail.members.length === 0}
          <EmptyState cause={t.noMembers} />
        {:else}
          <DataTable
            columns={memberColumns}
            rows={detail.members}
            rowKey="username"
            label={t.membersHeading}
            confirming={confirmingMember}
          >
            {#snippet cell(row, col)}
              {#if col.key === 'person'}
                <a class="row-link" href={`/admin/users/${encodeURIComponent(row.username)}`}>{row.display_name}</a>
                <span class="mono">{row.username}</span>
              {:else if col.key === 'status'}
                {row.status === 'active' ? t.statusActive : t.statusDeactivated}
              {:else if col.key === 'actions'}
                <Button size="mini" onclick={() => (confirmingMember = row.username)}>
                  {t.removeMember}<span class="sr"> {row.display_name}</span>
                </Button>
              {/if}
            {/snippet}
            {#snippet confirmRow(row)}
              {#await import('../ui/InlineConfirm.svelte') then { default: InlineConfirm }}
                <InlineConfirm
                  message={t.removeMemberConfirm(row.display_name, detail.group.name)}
                  confirmLabel={t.confirmRemoveMember}
                  cancelLabel={t.cancel}
                  onConfirm={() => removeMember(row)}
                  onCancel={() => (confirmingMember = undefined)}
                />
              {/await}
            {/snippet}
          </DataTable>
        {/if}

        {#await import('../parts/GroupAddMember.svelte') then { default: GroupAddMember }}
          <GroupAddMember onadd={addMember} />
        {/await}
      </section>

      <section class="section" aria-labelledby="delete-heading">
        <h2 id="delete-heading" class="subheading">{t.deleteHeading}</h2>
        <p class="note">{t.deleteNote}</p>
        <div>
          <Button variant="destructive" loading={deleting} onclick={openDelete}>
            {deleting ? t.deleting : t.deleteAction}
          </Button>
        </div>
      </section>
    {/if}
  </div>
</AdminShell>

{#if needConfirmDelete}
  {#await import('../ui/ConfirmDialog.svelte') then { default: ConfirmDialog }}
    <ConfirmDialog
      bind:open={confirmDeleteOpen}
      title={t.deleteConfirmTitle}
      message={detail ? t.deleteConfirmMessage(detail.group.name) : ''}
      confirmLabel={t.deleteConfirmAction}
      cancelLabel={t.cancel}
      onConfirm={deleteGroup}
    />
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

  .head {
    display: flex;
    flex-direction: column;
    gap: var(--s-1);
  }

  .desc,
  .note {
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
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

  .inline-form {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--s-3);
  }

  .row-link {
    font-weight: 600;
    text-decoration: none;
    margin-right: var(--s-2);
  }

  .row-link:hover {
    text-decoration: underline;
  }

  .mono {
    font-family: var(--font-mono);
    font-size: var(--t-small);
    color: var(--ink-muted);
  }

  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }
</style>
