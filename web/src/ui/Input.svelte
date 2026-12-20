<script>
  let {
    label,
    value = $bindable(''),
    type = 'text',
    id = undefined,
    name = undefined,
    placeholder = undefined,
    hint = undefined,
    error = undefined,
    disabled = false,
    required = false,
    large = false,
    autocomplete = undefined,
    oninput = undefined,
    onchange = undefined,
  } = $props()

  const uid = $props.id()
  let inputId = $derived(id ?? `input-${uid}`)
  let hintId = $derived(`${inputId}-hint`)
  let errorId = $derived(`${inputId}-error`)
  let describedBy = $derived(
    [hint ? hintId : null, error ? errorId : null].filter(Boolean).join(' ') || undefined,
  )
</script>

<div class="field" data-error={error ? 'true' : undefined} data-large={large ? 'true' : undefined}>
  <label class="label" for={inputId}>{label}</label>
  <input
    id={inputId}
    {name}
    {type}
    {placeholder}
    {disabled}
    {required}
    {autocomplete}
    bind:value
    class="control"
    aria-describedby={describedBy}
    aria-invalid={error ? 'true' : undefined}
    {oninput}
    {onchange}
  />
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
    font-weight: 600;
    color: var(--ink);
  }

  .control {
    width: 100%;
    height: var(--btn-h);
    padding: 0 var(--s-3);
    border: 1px solid var(--line-strong);
    border-radius: var(--r-2);
    background: var(--surface);
    color: var(--ink);
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    transition: border-color var(--motion-fast), background-color var(--motion-fast);
  }

  .control::placeholder {
    color: var(--ink-muted);
  }

  .field[data-large="true"] .control {
    height: var(--field-h-lg);
    font-size: var(--t-body);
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
    border-width: 2px;
  }

  .control:disabled {
    background: var(--sunken);
    color: var(--ink-muted);
    cursor: not-allowed;
    opacity: 0.7;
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
