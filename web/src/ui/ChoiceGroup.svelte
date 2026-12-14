<script>
  let {
    label,
    options = [],
    value = $bindable(undefined),
    disabled = false,
    hint = undefined,
    error = undefined,
    id = undefined,
    onchange = undefined,
    ...rest
  } = $props()

  const uid = $props.id()
  let groupId = $derived(id ?? `choice-${uid}`)
  let labelId = $derived(`${groupId}-label`)
  let hintId = $derived(`${groupId}-hint`)
  let errorId = $derived(`${groupId}-error`)
  let describedBy = $derived(
    [hint ? hintId : null, error ? errorId : null].filter(Boolean).join(' ') || undefined,
  )

  let items = $derived(
    options.map((opt) =>
      typeof opt === 'string'
        ? { value: opt, label: opt, disabled }
        : { value: opt.value, label: opt.label, disabled: disabled || Boolean(opt.disabled) },
    ),
  )

  let tabTargetIndex = $derived.by(() => {
    const selectedIdx = items.findIndex((item) => item.value === value && !item.disabled)
    if (selectedIdx !== -1) return selectedIdx
    return items.findIndex((item) => !item.disabled)
  })

  let buttonRefs = $state([])

  function selectIndex(index) {
    const item = items[index]
    if (!item || item.disabled) return
    if (value !== item.value) {
      value = item.value
      onchange?.(item.value)
    }
    buttonRefs[index]?.focus()
  }

  function findNextEnabled(startIndex, step) {
    const len = items.length
    if (len === 0) return -1
    for (let offset = 1; offset <= len; offset++) {
      const idx = (startIndex + step * offset + len) % len
      if (!items[idx].disabled) return idx
    }
    return -1
  }

  function handleKeydown(event, index) {
    if (disabled || items.length === 0) return

    let target = -1
    if (event.key === 'ArrowRight' || event.key === 'ArrowDown') {
      target = findNextEnabled(index, 1)
    } else if (event.key === 'ArrowLeft' || event.key === 'ArrowUp') {
      target = findNextEnabled(index, -1)
    } else if (event.key === 'Home') {
      target = items.findIndex((item) => !item.disabled)
    } else if (event.key === 'End') {
      for (let i = items.length - 1; i >= 0; i--) {
        if (!items[i].disabled) {
          target = i
          break
        }
      }
    }

    if (target !== -1) {
      event.preventDefault()
      selectIndex(target)
    }
  }
</script>

<div class="field" data-error={error ? 'true' : undefined}>
  <span id={labelId} class="label">{label}</span>
  <div
    {...rest}
    id={groupId}
    class="group"
    role="radiogroup"
    aria-labelledby={labelId}
    aria-describedby={describedBy}
  >
    {#each items as item, i (item.value)}
      <button
        bind:this={buttonRefs[i]}
        type="button"
        role="radio"
        class="option"
        aria-checked={value === item.value ? 'true' : 'false'}
        tabindex={i === tabTargetIndex ? 0 : -1}
        disabled={item.disabled}
        onclick={() => selectIndex(i)}
        onkeydown={(event) => handleKeydown(event, i)}
      >
        {item.label}
      </button>
    {/each}
  </div>
  {#if hint}
    <p id={hintId} class="hint">{hint}</p>
  {/if}
  {#if error}
    <p id={errorId} class="error" role="alert">{error}</p>
  {/if}
</div>

<style>
  .field {
    display: flex;
    flex-direction: column;
    gap: var(--s-1);
    align-items: flex-start;
  }

  .label {
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    font-weight: 500;
    color: var(--ink);
  }

  .group {
    display: inline-flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-1);
    padding: var(--s-1);
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--r-2);
  }

  .field[data-error="true"] .group {
    border-color: var(--del-ink);
  }

  .option {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    height: var(--row-h);
    padding: 0 var(--s-3);
    border: 1px solid transparent;
    border-radius: var(--r-1);
    background: transparent;
    color: var(--ink-muted);
    font-size: var(--t-ui);
    line-height: 1;
    font-weight: 500;
    cursor: pointer;
    user-select: none;
    transition:
      background-color var(--motion-fast),
      border-color var(--motion-fast),
      color var(--motion-fast);
  }

  .option:hover:not(:disabled):not([aria-checked="true"]) {
    background: var(--hover);
    color: var(--ink);
  }

  .option[aria-checked="true"] {
    background: var(--sel-bg);
    border-color: var(--sel-line);
    color: var(--action);
    font-weight: 600;
  }

  .option:focus-visible {
    outline: 2px solid var(--action);
    outline-offset: 2px;
  }

  .option:disabled {
    opacity: 0.55;
    cursor: not-allowed;
  }

  .hint {
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
  }

  .error {
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--del-ink);
  }

  @media (pointer: coarse) {
    .option {
      min-height: var(--touch-target);
    }
  }
</style>
