<script>
  import Tabs from './Tabs.svelte'
  let { mode = 'panels' } = $props()
  let current = $state('a')
  const items = [
    { id: 'a', label: 'Details', href: '/a' },
    { id: 'b', label: 'Members', href: '/b' },
    { id: 'c', label: 'Trash', href: '/c' },
  ]
</script>

<Tabs {items} bind:current {mode} label="Space settings">
  {#snippet panel(id)}<p>Panel {id}</p>{/snippet}
</Tabs>
