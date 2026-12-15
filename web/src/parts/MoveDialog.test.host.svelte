<script>
  import Button from '../ui/Button.svelte'
  import MoveDialog from './MoveDialog.svelte'

  let { page, pages, treeStatus = 'ready', onmove, onretry = undefined } = $props()
  let open = $state(false)
</script>

<Button variant="ghost" onclick={() => (open = true)}>Move to</Button>

<MoveDialog bind:open spaceKey="eng" {page} {pages} {treeStatus} {onmove} {onretry} />
