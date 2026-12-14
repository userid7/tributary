<script>
  let {
    label,
    options = [],
    value = $bindable(''),
    id = undefined,
    name = undefined,
    placeholder = undefined,
    hint = undefined,
    error = undefined,
    disabled = false,
    required = false,
    onchange = undefined,
    ...rest
  } = $props()

  const uid = $props.id()
  let selectId = $derived(id ?? `select-${uid}`)
  let hintId = $derived(`${selectId}-hint`)
  let errorId = $derived(`${selectId}-error`)
  let describedBy = $derived(
    [hint ? hintId : null, error ? errorId : null].filter(Boolean).join(' ') || undefined,
  )

  let items = $derived(
    options.map((opt) =>
      typeof opt === 'string' ? { value: opt, label: opt, disabled: false } : opt,
    ),
  )
</script>

<div class="field" data-error={error ? 'true' : undefined}>
  <label class="label" for={selectId}>{label}</label>
  <div class="select-wrap">
    <select
      {...rest}
      id={selectId}
      {name}
      {disabled}
      {required}
      bind:value
      class="control"
      aria-describedby={describedBy}
      aria-invalid={error ? 'true' : undefined}
      {onchange}
    >
      {#if placeholder !== undefined}
        <option value="" disabled={required}>{placeholder}</option>
      {/if}
      {#each items as opt (opt.value)}
        <option value={opt.value} disabled={opt.disabled}>{opt.label}</option>
      {/each}
    </select>
    <svg
      class="chevron"
      width="16"
      height="16"
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      stroke-width="1.5"
      stroke-linecap="square"
      stroke-linejoin="miter"
      aria-hidden="true"
    >
      <path d="M4 6l4 4 4-4" />
    </svg>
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
  }

  .label {
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    font-weight: 500;
    color: var(--ink);
  }

  .select-wrap {
    position: relative;
    display: flex;
    align-items: center;
  }

  .control {
    appearance: none;
    width: 100%;
    height: var(--btn-h);
    padding: 0 var(--s-6) 0 var(--s-3);
    border: 1px solid var(--line-strong);
    border-radius: var(--r-2);
    background: var(--surface);
    color: var(--ink);
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    cursor: pointer;
    transition: border-color var(--motion-fast), background-color var(--motion-fast);
  }

  .control:hover:not(:disabled) {
    border-color: var(--ink-muted);
  }

  .control:focus-visible {
    outline: 2px solid var(--action);
    outline-offset: 2px;
  }

  .field[data-error="true"] .control {
    border-color: var(--del-ink);
  }

  .control:disabled {
    background: var(--sunken);
    color: var(--ink-muted);
    cursor: not-allowed;
    opacity: 0.7;
  }

  .chevron {
    position: absolute;
    right: var(--s-2);
    pointer-events: none;
    color: var(--ink-muted);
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
    .control {
      min-height: var(--touch-target);
    }
  }
</style>
