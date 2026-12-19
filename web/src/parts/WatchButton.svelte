<script>
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'

  // Ghost toggle (DESIGN 5.24). The label never changes; `aria-pressed` says whether you watch the page.
  let { watching = false, busy = false, label, ontoggle } = $props()
</script>

<Button variant="ghost" aria-pressed={watching} loading={busy} onclick={ontoggle}>
  <Icon name={watching ? 'eye' : 'eye-off'} size={16} />{label}
</Button>
