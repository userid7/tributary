<script>
  import Menu from './Menu.svelte'
  import MenuItem from './MenuItem.svelte'
  let { onpick } = $props()
</script>

<button>Outside</button>
<Menu label="Page actions">
  <MenuItem onclick={() => onpick?.('rename')}>Rename</MenuItem>
  <MenuItem disabled>Move</MenuItem>
  <MenuItem danger onclick={() => onpick?.('delete')}>Move to trash</MenuItem>
</Menu>
