<script>
  import Header from '../parts/Header.svelte'
  import SpaceList from '../parts/SpaceList.svelte'
  import Button from '../ui/Button.svelte'
  import EmptyState from '../ui/EmptyState.svelte'
  import ErrorState from '../ui/ErrorState.svelte'
  import Loading from '../ui/Loading.svelte'
  import { api } from '../app/api.js'
  import { go } from '../app/router.svelte.js'
  import { session, logOut } from '../app/session.svelte.js'
  import { home as t } from '../app/strings/spaces.js'
  import { toggleTheme, theme } from '../app/theme.svelte.js'
  import { bar } from '../app/strings/account.js'

  let status = $state('loading')
  let spaces = $state([])
  let creating = $state(false)
  let isAdmin = $derived(session.user?.is_site_admin)

  async function load() {
    status = 'loading'
    const res = await api.get('/api/spaces')
    if (res.ok) {
      spaces = res.data.spaces
      status = 'ready'
    } else {
      status = 'error'
    }
  }

  async function createSpace(key, name) {
    const res = await api.post('/api/spaces', { key, name })
    if (res.ok) {
      creating = false
      go(`/s/${res.data.space.key}`)
    }
    return res
  }

  load()

  let emptyAction = $derived(
    isAdmin ? { label: t.emptyAdminAction, variant: 'primary', onclick: () => (creating = true) } : t.emptyMemberAction,
  )
</script>

<Header
  name={session.user?.display_name}
  profileHref="/profile"
  adminHref={isAdmin ? '/admin/users' : undefined}
  adminLabel={bar.admin}
  logoutLabel={t.logout}
  onlogout={logOut}
  ontheme={toggleTheme}
  themeLabel={theme.current === 'dark' ? bar.toLight : bar.toDark}
/>
<main class="main">
  <div class="top">
    <h1 class="heading">{t.heading}</h1>
    {#if isAdmin && status === 'ready' && spaces.length > 0}
      <Button variant="secondary" onclick={() => (creating = true)}>{t.createSpace}</Button>
    {/if}
  </div>

  {#if status === 'loading'}
    <Loading variant="rows" label={t.loading} />
  {:else if status === 'error'}
    <ErrorState title={t.errorTitle} cause={t.error} action={{ label: t.retry, onclick: load }} />
  {:else if spaces.length === 0}
    <EmptyState
      title={t.emptyTitle}
      cause={isAdmin ? t.emptyAdmin : t.emptyMember}
      action={emptyAction}
    />
  {:else}
    <SpaceList {spaces} label={t.heading} />
  {/if}
</main>

{#if isAdmin && creating}
  {#await import('../parts/CreateSpaceDialog.svelte') then { default: CreateSpaceDialog }}
    <CreateSpaceDialog bind:open={creating} oncreate={createSpace} />
  {/await}
{/if}

<style>
  .main {
    padding: var(--main-pad-top) var(--main-pad-x);
  }

  .top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-3);
    max-width: calc(var(--content-max) / 2);
    margin-bottom: var(--s-3);
  }

  .heading {
    margin: 0;
    font-size: var(--t-h3);
    line-height: var(--t-h3-lh);
    font-weight: 600;
  }

  @media (max-width: 639px) {
    .main {
      padding-left: var(--main-pad-x-mobile);
      padding-right: var(--main-pad-x-mobile);
    }
  }
</style>
