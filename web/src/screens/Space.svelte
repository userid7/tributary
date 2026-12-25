<script>
  import Header from '../parts/Header.svelte'
  import SpaceTree from '../parts/SpaceTree.svelte'
  import SpaceHome from '../parts/SpaceHome.svelte'
  import EmptyState from '../ui/EmptyState.svelte'
  import Loading from '../ui/Loading.svelte'
  import { api } from '../app/api.js'
  import { treeState, topLevelPages } from '../app/spaceTree.svelte.js'
  import { space as t } from '../app/strings/spaces.js'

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
</script>

<Header profileHref="/profile" />
<div class="space-shell">
  <!-- The tree asks about the space too, so it waits for the answer: a missing space is asked for once. -->
  {#if status === 'ready' || status === 'error'}
    <SpaceTree key={params.key} {canEdit} />
  {:else if status === 'loading'}
    <div class="sidebar-slot" aria-hidden="true"></div>
  {/if}
  <main class="main">
    <a class="back" href="/">{t.back}</a>
    {#if status === 'loading'}
      <Loading variant="rows" label={t.loading} />
    {:else if status === 'missing'}
      <EmptyState title={t.notFoundTitle} cause={t.notFound} action={{ label: t.home, href: '/' }} />
    {:else if status === 'error'}
      {#await import('../ui/ErrorState.svelte') then { default: ErrorState }}<ErrorState title={t.errorTitle} cause={t.error} action={{ label: t.retry, onclick: () => load(params.key) }} />{/await}
    {:else}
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
    gap: var(--block-gap);
    padding: var(--page-top) var(--page-x);
  }

  .back {
    align-self: flex-start;
    font-size: var(--t-ui);
    color: var(--action);
  }

  .sidebar-slot {
    width: var(--sidebar-w);
    flex-shrink: 0;
    background: var(--chrome);
    border-right: 1px solid var(--line);
  }

  @media (max-width: 1023px) {
    .space-shell {
      flex-direction: column;
    }

    .sidebar-slot {
      display: none;
    }
  }
</style>
