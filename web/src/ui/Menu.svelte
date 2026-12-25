<script>
  import Popover from './Popover.svelte'

  let { label, variant = 'secondary', size = 'default', align = 'start', up = false, open = $bindable(false), children } = $props()

  function onpanelkeydown(event) {
    const items = [...event.currentTarget.querySelectorAll('[role="menuitem"]:not(:disabled)')]
    const i = items.indexOf(document.activeElement)
    const next = {
      ArrowDown: (i + 1) % items.length,
      ArrowUp: (i <= 0 ? items.length : i) - 1,
      Home: 0,
      End: items.length - 1,
    }[event.key]
    if (event.key === 'Tab') {
      open = false
    } else if (next !== undefined) {
      event.preventDefault()
      items[next]?.focus()
    }
  }

  function onclick(event) {
    if (event.target.closest('[role="menuitem"]')) open = false
  }
</script>

<Popover bind:open {label} {variant} {size} {align} {up} panelRole="menu" initialFocus='[role="menuitem"]:not(:disabled)' {onpanelkeydown}>
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="items" {onclick}>{@render children?.()}</div>
</Popover>

<style>
  .items {
    display: flex;
    flex-direction: column;
  }
</style>
