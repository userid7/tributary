<script>
  import { setContext } from 'svelte'

  const TOOLBAR_KEY = Symbol.for('tributary-toolbar')

  let { label, orientation = 'horizontal', children = undefined } = $props()

  let toolbarEl = $state(null)
  let activeId = $state(null)

  setContext(TOOLBAR_KEY, {
    get activeId() {
      return activeId
    },
    setActive(id) {
      activeId = id
    },
  })

  function enabledButtons() {
    if (!toolbarEl) return []
    return [...toolbarEl.querySelectorAll('[data-toolbar-btn]:not(:disabled)')]
  }

  $effect(() => {
    const buttons = enabledButtons()
    if (buttons.length === 0) {
      activeId = null
      return
    }
    const stillValid = buttons.some((btn) => btn.dataset.toolbarId === activeId)
    if (!stillValid) {
      activeId = buttons[0].dataset.toolbarId
    }
  })

  function handleKeydown(event) {
    const buttons = enabledButtons()
    if (buttons.length === 0) return

    const current = buttons.indexOf(document.activeElement)
    const i =
      current !== -1
        ? current
        : Math.max(
            0,
            buttons.findIndex((b) => b.dataset.toolbarId === activeId),
          )
    const last = buttons.length - 1
    const prevKey = orientation === 'vertical' ? 'ArrowUp' : 'ArrowLeft'
    const nextKey = orientation === 'vertical' ? 'ArrowDown' : 'ArrowRight'

    let next = -1
    if (event.key === nextKey) {
      next = i === last ? 0 : i + 1
    } else if (event.key === prevKey) {
      next = i === 0 ? last : i - 1
    } else if (event.key === 'Home') {
      next = 0
    } else if (event.key === 'End') {
      next = last
    }

    if (next === -1) return
    event.preventDefault()
    const target = buttons[next]
    activeId = target.dataset.toolbarId
    target.focus()
  }
</script>

<!-- svelte-ignore a11y_interactive_supports_focus -->
<div
  bind:this={toolbarEl}
  role="toolbar"
  aria-label={label}
  aria-orientation={orientation === 'vertical' ? 'vertical' : undefined}
  class="toolbar"
  data-orientation={orientation}
  onkeydown={handleKeydown}
>
  {@render children?.()}
</div>

<style>
  .toolbar {
    display: inline-flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-1);
    padding: var(--s-1);
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--r-2);
  }

  .toolbar[data-orientation='vertical'] {
    flex-direction: column;
    align-items: stretch;
  }
</style>
