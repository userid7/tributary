<script>
  import Icon from './Icon.svelte'

  let {
    icon,
    label,
    size = 16,
    pressed = undefined,
    expanded = undefined,
    disabled = false,
    type = 'button',
    'aria-controls': controls = undefined,
    onclick = undefined,
  } = $props()

  function handleClick(event) {
    if (disabled) {
      event.preventDefault()
      event.stopPropagation()
      return
    }
    onclick?.(event)
  }
</script>

<button
  {type}
  class="icon-btn"
  aria-label={label}
  title={label}
  aria-pressed={pressed === undefined ? undefined : pressed}
  aria-expanded={expanded === undefined ? undefined : expanded}
  aria-controls={controls}
  {disabled}
  onclick={handleClick}
>
  <Icon name={icon} {size} />
</button>

<style>
  .icon-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: var(--btn-h);
    height: var(--btn-h);
    padding: 0;
    border: 1px solid transparent;
    border-radius: var(--r-2);
    background: transparent;
    color: var(--ink-muted);
    cursor: pointer;
    user-select: none;
    transition:
      background-color var(--motion-fast),
      border-color var(--motion-fast),
      color var(--motion-fast);
  }

  .icon-btn:hover:not(:disabled) {
    background: var(--hover);
    color: var(--ink);
  }

  .icon-btn[aria-pressed='true'] {
    background: var(--sel-bg);
    color: var(--action);
  }

  .icon-btn[aria-pressed='true']:hover:not(:disabled) {
    color: var(--action-hover);
  }

  .icon-btn:focus-visible {
    outline: 2px solid var(--action);
    outline-offset: 2px;
  }

  .icon-btn:disabled {
    opacity: 0.55;
    cursor: not-allowed;
  }

  @media (pointer: coarse) {
    .icon-btn {
      width: var(--touch-target);
      height: var(--touch-target);
    }
  }
</style>
