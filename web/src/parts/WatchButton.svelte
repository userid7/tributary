<script>
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'

  // Ghost toggle (DESIGN 5.24). `label` is "Watch", `onLabel` is "Watching"; `aria-pressed`, the eye icon,
  // the label and the accent border all say whether you watch the page or ticket.
  let { watching = false, busy = false, label, onLabel = label, ontoggle } = $props()

  // A busy button is disabled, so the browser drops its focus: it takes it back when the call ends.
  let pressed = null
  function press(event) {
    pressed = event.currentTarget
    ontoggle?.()
  }
  $effect(() => {
    if (busy || !pressed) return
    if (document.activeElement === document.body) pressed.focus()
    pressed = null
  })
</script>

<Button variant="ghost" aria-pressed={watching} loading={busy} onclick={press}>
  <Icon name={watching ? 'eye' : 'eye-off'} size={16} />{watching ? onLabel : label}
</Button>
