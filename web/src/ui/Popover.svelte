<script>
  import { tick } from 'svelte'
  import Button from './Button.svelte'

  let {
    open = $bindable(false),
    label,
    variant = 'secondary',
    size = 'default',
    align = 'start',
    up = false, // opens above the button (a bar at the bottom of the screen)
    panelRole = 'dialog',
    panelLabel = label,
    initialFocus = undefined,
    onpanelkeydown = undefined,
    children,
  } = $props()

  const uid = $props.id()
  const panelId = `popover-${uid}`
  let root = $state(null)
  let panel = $state(null)
  let wasOpen = false
  let skipRefocus = false

  const EDGE = 8
  const FOCUSABLE = 'a[href], button:not([disabled]), input:not([disabled]), textarea:not([disabled]), select:not([disabled])'
  const trigger = () => root?.querySelector('[aria-controls]')

  $effect(() => {
    if (open && !wasOpen) {
      wasOpen = true
      tick().then(() => (panel?.querySelector(initialFocus ?? FOCUSABLE) ?? panel)?.focus())
    } else if (!open && wasOpen) {
      wasOpen = false
      if (!skipRefocus) trigger()?.focus()
      skipRefocus = false
    }
  })

  // Keeps the panel 8 px inside the viewport (DESIGN 7.1 S4): the side `align` asks for when it fits,
  // else the other side, else pushed in. Measured again when the window or the panel's content changes.
  function place() {
    const view = document.documentElement.clientWidth
    if (!panel || !view) return
    panel.style.width = panel.style.left = panel.style.right = ''
    const { width } = panel.getBoundingClientRect()
    const box = root.getBoundingClientRect()
    const sides = align === 'end' ? [box.right - width, box.left] : [box.left, box.right - width]
    const max = view - EDGE - width
    const left = sides.find((x) => x >= EDGE && x <= max) ?? Math.max(EDGE, Math.min(sides[0], max))
    panel.style.width = `${width}px`
    panel.style.left = `${left - box.left}px`
    panel.style.right = 'auto'
  }

  $effect(() => {
    if (!open || !panel) return
    place()
    const watch = new MutationObserver(place)
    watch.observe(panel, { childList: true, subtree: true })
    window.addEventListener('resize', place)
    return () => {
      watch.disconnect()
      window.removeEventListener('resize', place)
    }
  })

  $effect(() => {
    if (!open) return
    const onKey = (e) => {
      if (e.key === 'Escape') {
        e.preventDefault()
        open = false
      }
    }
    const onClick = (e) => {
      if (root && !root.contains(e.target)) {
        skipRefocus = true
        open = false
      }
    }
    window.addEventListener('keydown', onKey)
    window.addEventListener('click', onClick)
    return () => {
      window.removeEventListener('keydown', onKey)
      window.removeEventListener('click', onClick)
    }
  })
</script>

<span class="root" bind:this={root}>
  <Button
    {variant}
    {size}
    aria-haspopup={panelRole}
    aria-expanded={open}
    aria-controls={panelId}
    onclick={() => (open = !open)}
  >
    {label}
  </Button>
  {#if open}
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <div
      bind:this={panel}
      class="panel"
      data-align={align}
      data-up={up ? 'true' : undefined}
      id={panelId}
      role={panelRole}
      aria-label={panelLabel}
      tabindex="-1"
      onkeydown={onpanelkeydown}
    >
      {@render children?.()}
    </div>
  {/if}
</span>

<style>
  .root {
    position: relative;
    display: inline-block;
  }

  .panel {
    position: absolute;
    top: calc(100% + var(--s-1));
    z-index: 50;
    min-width: min(var(--menu-min-w), calc(100vw - var(--s-4)));
    max-width: min(var(--popover-max-w), calc(100vw - var(--s-4)));
    padding: var(--s-2);
    background: var(--surface);
    color: var(--ink);
    border: 1px solid var(--line);
    border-radius: var(--r-3);
    box-shadow: var(--shadow-float);
  }

  .panel[data-up] {
    top: auto;
    bottom: calc(100% + var(--s-1));
  }

  .panel[data-align='start'] {
    left: 0;
  }

  .panel[data-align='end'] {
    right: 0;
  }

  .panel:focus {
    outline: none;
  }
</style>
