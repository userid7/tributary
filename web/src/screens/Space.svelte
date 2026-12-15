<script>
  import Header from '../parts/Header.svelte'
  import SpaceTree from '../parts/SpaceTree.svelte'
  import SpaceHome from '../parts/SpaceHome.svelte'
  import EmptyState from '../ui/EmptyState.svelte'
  import ErrorState from '../ui/ErrorState.svelte'
  import Button from '../ui/Button.svelte'
  import Loading from '../ui/Loading.svelte'
  import { api } from '../app/api.js'
  import { session, logOut } from '../app/session.svelte.js'
  import { treeState, topLevelPages } from '../app/spaceTree.svelte.js'
  import { space as t } from '../app/strings/spaces.js'
  import { settings } from '../app/strings/settings.js'

  let { params } = $props()

  let status = $state('loading')
  let space = $state(null)
  let canEdit = $derived(space?.role === 'admin' || space?.role === 'editor')
  let pages = $derived(topLevelPages(treeState(params.key).pages))

  async function load(key) {
    status = 'loading'
    const res = await api.get(`/api/spaces/${encodeURIComponent(key)}`)
    if (res.ok) {
      space = res.data.space
      status = 'ready'
    } else {
      status = res.status === 404 ? 'missing' : 'error'
    }
  }

  $effect(() => {
    load(params.key)
  })
  import { toggleTheme, theme } from '../app/theme.svelte.js'
  import { bar } from '../app/strings/account.js'
</script>

<Header
  name={session.user?.display_name}
  profileHref="/profile"
  adminHref={session.user?.is_site_admin ? '/admin/users' : undefined}
  adminLabel={bar.admin}
  logoutLabel={t.logout}
  onlogout={logOut}
  ontheme={toggleTheme}
  themeLabel={theme.current === 'dark' ? bar.toLight : bar.toDark}
/>
<div class="space-shell">
  {#if status !== 'missing'}
    <SpaceTree key={params.key} {canEdit} />
  {/if}
  <main class="main">
    <a class="back" href="/">{t.back}</a>
    {#if status === 'loading'}
      <Loading variant="rows" label={t.loading} />
    {:else if status === 'missing'}
      <EmptyState title={t.notFoundTitle} cause={t.notFound} action={{ label: t.home, href: '/' }} />
    {:else if status === 'error'}
      <ErrorState title={t.errorTitle} cause={t.error} action={{ label: t.retry, onclick: () => load(params.key) }} />
    {:else}
      {#if space.role === 'admin'}
        <Button href={`/s/${encodeURIComponent(space.key)}/settings`}>{settings.open}</Button>
      {/if}
      <SpaceHome {space} {pages} />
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

  .back {
    align-self: flex-start;
    font-size: var(--t-ui);
    color: var(--action);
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
