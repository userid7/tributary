<script>
  let {
    variant = 'secondary',
    size = 'default',
    type = 'button',
    form = undefined, // id of a form elsewhere (a dialog footer submits the form in its body)
    disabled = false,
    loading = false,
    block = false,
    href = undefined,
    onclick = undefined,
    'aria-haspopup': haspopup = undefined,
    'aria-expanded': expanded = undefined,
    'aria-controls': controls = undefined,
    'aria-describedby': describedBy = undefined,
    'aria-pressed': pressed = undefined,
    children,
  } = $props()

  let inactive = $derived(disabled || loading)

  function handleClick(event) {
    if (inactive) {
      event.preventDefault()
      event.stopPropagation()
      return
    }
    onclick?.(event)
  }
</script>

{#if href !== undefined}
  <a
    {href}
    class="btn"
    data-variant={variant}
    data-size={size}
    data-block={block ? 'true' : undefined}
    data-loading={loading ? 'true' : undefined}
    aria-disabled={inactive ? 'true' : undefined}
    aria-busy={loading ? 'true' : undefined}
    tabindex={inactive ? -1 : undefined}
    onclick={handleClick}
  >
    {@render children?.()}
  </a>
{:else}
  <button
    {type}
    {form}
    class="btn"
    disabled={inactive}
    aria-haspopup={haspopup}
    aria-expanded={expanded}
    aria-controls={controls}
    aria-describedby={describedBy}
    aria-pressed={pressed}
    data-variant={variant}
    data-size={size}
    data-block={block ? 'true' : undefined}
    data-loading={loading ? 'true' : undefined}
    aria-busy={loading ? 'true' : undefined}
    onclick={handleClick}
  >
    {@render children?.()}
  </button>
{/if}

<style>
  .btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: var(--s-2);
    height: var(--btn-h);
    padding: 0 var(--s-3);
    border-radius: var(--r-2);
    border: 1px solid transparent;
    font-family: var(--font-sans);
    font-size: var(--t-ui);
    line-height: 1;
    font-weight: 600;
    text-decoration: none;
    white-space: nowrap;
    cursor: pointer;
    user-select: none;
    transition:
      background-color var(--motion-fast),
      border-color var(--motion-fast),
      color var(--motion-fast);
  }

  .btn[data-size="mini"] {
    height: var(--btn-h-mini);
    padding: 0 var(--s-2);
    font-size: var(--t-small);
  }

  .btn[data-size="large"] {
    height: var(--field-h-lg);
    font-size: var(--t-body);
  }

  .btn[data-block="true"] {
    display: flex;
    width: 100%;
  }

  .btn[data-variant="primary"] {
    background: var(--action);
    color: var(--on-action);
  }

  .btn[data-variant="primary"]:hover:not(:disabled):not([aria-disabled="true"]) {
    background: var(--action-hover);
  }

  .btn[data-variant="secondary"] {
    background: var(--surface);
    border-color: var(--line-strong);
    color: var(--ink);
  }

  .btn[data-variant="secondary"]:hover:not(:disabled):not([aria-disabled="true"]) {
    background: var(--hover);
  }

  .btn[data-variant="ghost"] {
    background: transparent;
    color: var(--ink-muted);
  }

  .btn[data-variant="ghost"]:hover:not(:disabled):not([aria-disabled="true"]) {
    background: var(--hover);
    color: var(--ink);
  }

  .btn[data-variant="ghost"][aria-pressed="true"],
  .btn[data-variant="ghost"][aria-pressed="true"]:hover:not(:disabled):not([aria-disabled="true"]) {
    background: var(--sel-bg);
    border-color: var(--action); /* the tint alone is 1.18:1 on the page; the border is 8.3:1 (light) and 8.5:1 (dark) */
    color: var(--action);
  }

  .btn[data-variant="destructive"] {
    background: var(--surface);
    border-color: var(--line-strong);
    color: var(--del-ink);
  }

  .btn[data-variant="destructive"]:hover:not(:disabled):not([aria-disabled="true"]) {
    background: var(--del-bg);
  }

  .btn:focus-visible {
    outline: 2px solid var(--action);
    outline-offset: 2px;
  }

  .btn:disabled,
  .btn[aria-disabled="true"] {
    opacity: 0.55;
    cursor: not-allowed;
  }

  .btn[data-loading="true"] {
    cursor: progress;
  }

  @media (pointer: coarse) {
    .btn {
      min-height: var(--touch-target);
    }
  }
</style>
