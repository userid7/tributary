<script module>
  let loadedPageTree = null
</script>

<script>
  import { treeState, loadTree, refreshTree } from '../app/spaceTree.svelte.js'

  let { key, currentId = undefined, canEdit = false } = $props()

  let PageTree = $state(loadedPageTree)
  let state = $derived(treeState(key))

  $effect(() => {
    if (!PageTree) {
      import('./PageTree.svelte').then((m) => {
        loadedPageTree = m.default
        PageTree = m.default
      })
    }
  })

  $effect(() => {
    loadTree(key)
  })
</script>

{#if state.status !== 'missing'}
  {#if PageTree}
    <PageTree
      spaceKey={key}
      pages={state.pages}
      status={state.status}
      {currentId}
      {canEdit}
      onretry={() => refreshTree(key)}
    />
  {:else}
    <div class="sidebar-slot" aria-hidden="true"></div>
  {/if}
{/if}

<style>
  .sidebar-slot {
    width: var(--sidebar-w);
    flex-shrink: 0;
    background: var(--chrome);
    border-right: 1px solid var(--line);
  }

  @media (max-width: 1023px) {
    .sidebar-slot {
      display: none;
    }
  }
</style>
