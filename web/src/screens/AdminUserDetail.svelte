<script>
  import AdminShell from '../parts/AdminShell.svelte'
  import ReadonlyField from '../ui/ReadonlyField.svelte'
  import DataTable from '../ui/DataTable.svelte'
  import EmptyState from '../ui/EmptyState.svelte'
  import ErrorState from '../ui/ErrorState.svelte'
  import Loading from '../ui/Loading.svelte'
  import { api } from '../app/api.js'
  import { session } from '../app/session.svelte.js'
  import { roles } from '../app/strings/spaces.js'
  import { userDetail as t } from '../app/strings/admin.js'

  let { params } = $props()

  let status = $state('loading')
  let detail = $state(null)

  const spaceColumns = [
    { key: 'name', label: t.spaceCol },
    { key: 'role', label: t.roleCol },
  ]

  const groupColumns = [{ key: 'name', label: t.groupCol }]

  async function load(username) {
    if (!session.user?.is_site_admin) return
    status = 'loading'
    const res = await api.get(`/api/admin/users/${encodeURIComponent(username)}`)
    if (res.ok) {
      detail = res.data
      status = 'ready'
    } else {
      status = res.status === 404 ? 'missing' : 'error'
    }
  }

  function formatTime(unix) {
    if (!unix) return t.neverLoggedIn
    return new Date(unix * 1000).toLocaleString()
  }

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
          <ReadonlyField label={t.lastLogin} value={formatTime(detail.user.last_login_at)} />
        </div>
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
          <DataTable columns={groupColumns} rows={detail.groups} rowKey="id" label={t.groupsHeading} />
        {/if}
      </section>
    {/if}
  </div>
</AdminShell>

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
</style>
