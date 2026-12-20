<script>
  import { getContext } from 'svelte'
  import Icon from './Icon.svelte'

  const TOOLBAR_KEY = Symbol.for('tributary-toolbar')

  let {
    label,
    icon = undefined,
    size = 16,
    pressed = undefined,
    disabled = false,
    onclick = undefined,
    children = undefined,
  } = $props()

  const uid = $props.id()
  const itemId = `tb-${uid}`
  const ctx = getContext(TOOLBAR_KEY)

  let tabIndex = $derived(
    ctx ? (ctx.activeId === itemId && !disabled ? 0 : -1) : disabled ? -1 : 0,
  )

  function handleFocus() {
    if (!disabled) {
      ctx?.setActive(itemId)
    }
  }

  function handleClick(event) {
    if (disabled) {
      event.preventDefault()
      event.stopPropagation()
      return
    }
    ctx?.setActive(itemId)
    onclick?.(event)
  }
</script>

<button
  type="button"
  class="tb-btn"
  aria-label={label}
  title={label}
  aria-pressed={pressed === undefined ? undefined : pressed}
  tabindex={tabIndex}
  {disabled}
  data-toolbar-btn="true"
  data-toolbar-id={itemId}
  onfocus={handleFocus}
  onclick={handleClick}
>
  {#if icon}
    <Icon name={icon} {size} />
  {/if}
  {#if children}
    {@render children()}
  {/if}
</button>

<style>
  .tb-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: var(--s-1);
    min-width: var(--row-h);
    height: var(--row-h);
    padding: 0 var(--s-1);
    border: 1px solid transparent;
    border-radius: var(--r-1);
    background: transparent;
    color: var(--ink-muted);
    font-size: var(--t-ui);
    line-height: 1;
    font-weight: 600;
    cursor: pointer;
    user-select: none;
    transition:
      background-color var(--motion-fast),
      border-color var(--motion-fast),
      color var(--motion-fast);
  }

  .tb-btn:hover:not(:disabled):not([aria-pressed='true']) {
    background: var(--hover);
    color: var(--ink);
  }

  .tb-btn[aria-pressed='true'] {
    background: var(--sel-bg);
    border-color: var(--sel-line);
    color: var(--action);
    font-weight: 600;
  }

  .tb-btn:focus-visible {
    outline: 2px solid var(--action);
    outline-offset: 2px;
  }

  .tb-btn:disabled {
    opacity: 0.55;
    cursor: not-allowed;
  }

  @media (pointer: coarse) {
    .tb-btn {
      min-width: var(--touch-target);
      min-height: var(--touch-target);
    }
  }
</style>
