<script>
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'

  // Ghost toggle (DESIGN 5.24). `label` is "Watch", `onLabel` is "Watching"; `aria-pressed`, the eye icon,
  // the label and the accent border all say whether you watch the page or ticket.
  let { watching = false, busy = false, label, onLabel = label, ontoggle } = $props()
</script>

<Button variant="ghost" aria-pressed={watching} loading={busy} onclick={ontoggle}>
  <Icon name={watching ? 'eye' : 'eye-off'} size={16} />{watching ? onLabel : label}
</Button>
