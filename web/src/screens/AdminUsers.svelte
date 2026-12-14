<script>
  import { onDestroy } from 'svelte'
  import AdminShell from '../parts/AdminShell.svelte'
  import Button from '../ui/Button.svelte'
  import Input from '../ui/Input.svelte'
  import Select from '../ui/Select.svelte'
  import DataTable from '../ui/DataTable.svelte'
  import EmptyState from '../ui/EmptyState.svelte'
  import ErrorState from '../ui/ErrorState.svelte'
  import Loading from '../ui/Loading.svelte'
  import { api } from '../app/api.js'
  import { session } from '../app/session.svelte.js'
  import { usersList as t } from '../app/strings/admin.js'

  let status = $state('loading')
  let users = $state([])
  let nextCursor = $state(null)
  let query = $state('')
  let statusFilter = $state('all')
  let loadingMore = $state(false)
  let loadMoreError = $state(false)
  let creating = $state(false)

  let searchTimer = null
  let seq = 0

  const columns = [
    { key: 'display_name', label: t.columns.name },
    { key: 'username', label: t.columns.username },
    { key: 'is_site_admin', label: t.columns.siteAdmin },
    { key: 'status', label: t.columns.status },
    { key: 'last_login_at', label: t.columns.lastLogin },
  ]

  function buildUrl(cursor = null) {
    const params = new URLSearchParams()
    const q = query.trim()
    if (q) params.set('q', q)
    if (statusFilter && statusFilter !== 'all') params.set('status', statusFilter)
    if (cursor) params.set('cursor', cursor)
    const qs = params.toString()
    return qs ? `/api/admin/users?${qs}` : '/api/admin/users'
  }

  async function load() {
    if (!session.user?.is_site_admin) return
    const id = ++seq
    status = 'loading'
    loadMoreError = false
    const res = await api.get(buildUrl())
    if (id !== seq) return
    if (res.ok) {
      users = res.data.users
      nextCursor = res.data.next_cursor ?? null
      status = 'ready'
    } else {
      status = 'error'
    }
  }

  async function loadMore() {
    if (!nextCursor || loadingMore) return
    loadingMore = true
    loadMoreError = false
    const res = await api.get(buildUrl(nextCursor))
    loadingMore = false
    if (res.ok) {
      users = [...users, ...res.data.users]
      nextCursor = res.data.next_cursor ?? null
    } else {
      loadMoreError = true
    }
  }

  function scheduleSearch() {
    clearTimeout(searchTimer)
    searchTimer = setTimeout(() => {
      load()
    }, 150)
  }

  function clearFilters() {
    clearTimeout(searchTimer)
    query = ''
    statusFilter = 'all'
    load()
  }

  async function createUser(username, displayName, isSiteAdmin) {
    const res = await api.post('/api/admin/users', {
      username,
      display_name: displayName,
      is_site_admin: isSiteAdmin,
    })
    if (res.ok) {
      load()
    }
    return res
  }

  function formatTime(unix) {
    if (!unix) return null
    const d = new Date(unix * 1000)
    return { iso: d.toISOString(), text: d.toLocaleString() }
  }

  let hasFilter = $derived(query.trim().length > 0 || statusFilter !== 'all')

  onDestroy(() => clearTimeout(searchTimer))
  load()
</script>

<AdminShell current="users">
  <div class="page">
    <div class="top">
      <h1 class="heading">{t.heading}</h1>
      <Button variant="primary" onclick={() => (creating = true)}>{t.createUser}</Button>
    </div>

    <div class="filters">
      <div class="search">
        <Input
          label={t.searchLabel}
          name="user-search"
          type="search"
          placeholder={t.searchPlaceholder}
          bind:value={query}
          oninput={scheduleSearch}
        />
      </div>
      <div class="status-filter">
        <Select
          label={t.statusLabel}
          name="user-status"
          options={t.statusOptions}
          bind:value={statusFilter}
          onchange={(e) => {
            statusFilter = e.currentTarget.value
            clearTimeout(searchTimer)
            load()
          }}
        />
      </div>
    </div>

    {#if status === 'loading'}
      <Loading variant="rows" label={t.loading} />
    {:else if status === 'error'}
      <ErrorState title={t.errorTitle} cause={t.error} action={{ label: t.retry, onclick: load }} />
    {:else if users.length === 0}
      {#if hasFilter}
        <EmptyState
          title={t.emptyFilteredTitle}
          cause={t.emptyFiltered(query.trim())}
          action={{ label: t.clearFilters, onclick: clearFilters }}
        />
      {:else}
        <EmptyState
          title={t.emptyTitle}
          cause={t.empty}
          action={{ label: t.createUser, variant: 'primary', onclick: () => (creating = true) }}
        />
      {/if}
    {:else}
      <DataTable {columns} rows={users} rowKey="username" label={t.heading}>
        {#snippet cell(row, col)}
          {#if col.key === 'display_name'}
            <a class="user-link" href={`/admin/users/${encodeURIComponent(row.username)}`}>{row.display_name}</a>
          {:else if col.key === 'username'}
            <span class="mono">{row.username}</span>
          {:else if col.key === 'is_site_admin'}
            {row.is_site_admin ? t.yes : t.no}
          {:else if col.key === 'status'}
            {row.status === 'active' ? t.statusActive : t.statusDeactivated}
          {:else if col.key === 'last_login_at'}
            {@const loginTime = formatTime(row.last_login_at)}
            {#if loginTime}
              <time datetime={loginTime.iso} title={loginTime.text}>{loginTime.text}</time>
            {:else}
              {t.neverLoggedIn}
            {/if}
          {/if}
        {/snippet}
      </DataTable>

      {#if loadMoreError}
        <ErrorState cause={t.loadMoreError} action={{ label: t.retry, onclick: loadMore }} />
      {:else if nextCursor}
        <div class="more">
          <Button variant="secondary" loading={loadingMore} onclick={loadMore}>
            {loadingMore ? t.loadingMore : t.loadMore}
          </Button>
        </div>
      {/if}
    {/if}
  </div>
</AdminShell>

{#if creating}
  {#await import('../parts/CreateUserDialog.svelte') then { default: CreateUserDialog }}
    <CreateUserDialog bind:open={creating} oncreate={createUser} />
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

  .heading {
    margin: 0;
    font-size: var(--t-h2);
    line-height: var(--t-h2-lh);
    letter-spacing: var(--t-h2-ls);
    font-weight: 600;
  }

  .filters {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-3);
    align-items: flex-end;
  }

  .search {
    flex: 1 1 240px;
  }

  .status-filter {
    flex: 0 0 180px;
  }

  .user-link {
    font-weight: 600;
    text-decoration: none;
  }

  .user-link:hover {
    text-decoration: underline;
  }

  .mono {
    font-family: var(--font-mono);
    font-size: var(--t-small);
    color: var(--ink-muted);
  }

  .more {
    display: flex;
    justify-content: flex-start;
  }
</style>
