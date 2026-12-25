<script>
  import AdminShell from '../parts/AdminShell.svelte'
  import Button from '../ui/Button.svelte'
  import DataTable from '../ui/DataTable.svelte'
  import EmptyState from '../ui/EmptyState.svelte'
  import ErrorState from '../ui/ErrorState.svelte'
  import Loading from '../ui/Loading.svelte'
  import { pushToast } from '../ui/toast.svelte.js'
  import { api } from '../app/api.js'
  import { session } from '../app/session.svelte.js'
  import { refocus } from '../app/focus.js'
  import { groupsList as t } from '../app/strings/groups.js'

  let status = $state('loading')
  let groups = $state([])
  let creating = $state(false)
  let page = $state(null)
  let firstMade = false
  // With no groups the empty state holds the one primary button (DESIGN 7.1 S1).
  let none = $derived(status === 'ready' && groups.length === 0)
  let seq = 0

  const columns = [
    { key: 'name', label: t.columns.name },
    { key: 'description', label: t.columns.description },
    { key: 'member_count', label: t.columns.members },
  ]

  async function load() {
    if (!session.user?.is_site_admin) return
    const id = ++seq
    status = 'loading'
    const res = await api.get('/api/admin/groups')
    if (id !== seq) return
    if (res.ok) {
      groups = res.data.groups
      status = 'ready'
    } else {
      status = 'error'
    }
  }

  async function createGroup(name, description) {
    const res = await api.post('/api/admin/groups', { name, description })
    if (res.ok) {
      pushToast({ message: t.createdToast(res.data.group.name) })
      firstMade = none
      load()
    }
    return res
  }

  // The first group takes the empty state's button with it: focus the header button.
  $effect(() => {
    if (!creating && firstMade && status === 'ready') {
      firstMade = false
      refocus(() => page.querySelector('.top button'))
    }
  })

  load()
</script>

<AdminShell current="groups">
  <div class="page" bind:this={page}>
    <div class="top">
      <h1 class="heading">{t.heading}</h1>
      {#if !none}
        <Button variant="primary" onclick={() => (creating = true)}>{t.createGroup}</Button>
      {/if}
    </div>

    {#if status === 'loading'}
      <Loading variant="rows" label={t.loading} />
    {:else if status === 'error'}
      <ErrorState title={t.errorTitle} cause={t.error} action={{ label: t.retry, onclick: load }} />
    {:else if none}
      <EmptyState
        title={t.emptyTitle}
        cause={t.empty}
        action={{ label: t.emptyAction, variant: 'primary', onclick: () => (creating = true) }}
      />
    {:else}
      <DataTable {columns} rows={groups} rowKey="id" label={t.heading}>
        {#snippet cell(row, col)}
          {#if col.key === 'name'}
            <a class="group-link" href={`/admin/groups/${row.id}`}>{row.name}</a>
          {:else if col.key === 'description'}
            {#if row.description}
              {row.description}
            {:else}
              <span class="muted">{t.noDescription}</span>
            {/if}
          {:else if col.key === 'member_count'}
            {row.member_count}
          {/if}
        {/snippet}
      </DataTable>
    {/if}
  </div>
</AdminShell>

{#if creating}
  {#await import('../parts/CreateGroupDialog.svelte') then { default: CreateGroupDialog }}
    <CreateGroupDialog bind:open={creating} oncreate={createGroup} />
  {/await}
{/if}

<style>
  .page {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
    max-width: var(--content-max);
  }

  .top {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-3);
  }

  .group-link {
    font-weight: 600;
    text-decoration: none;
  }

  .group-link:hover {
    text-decoration: underline;
  }

  .muted {
    color: var(--ink-muted);
    font-size: var(--t-small);
  }
</style>
