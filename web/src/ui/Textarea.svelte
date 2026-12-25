<script>
  let {
    label,
    value = $bindable(''),
    id = undefined,
    name = undefined,
    placeholder = undefined,
    hint = undefined,
    error = undefined,
    disabled = false,
    readonly = false,
    required = false,
    rows = 4,
    oninput = undefined,
    onchange = undefined,
    onkeydown = undefined,
    onkeyup = undefined,
    onclick = undefined,
    element = $bindable(undefined),
    activedescendant = undefined,
    controls = undefined,
  } = $props()

  const uid = $props.id()
  let textareaId = $derived(id ?? `textarea-${uid}`)
  let hintId = $derived(`${textareaId}-hint`)
  let errorId = $derived(`${textareaId}-error`)
  let describedBy = $derived(
    [hint ? hintId : null, error ? errorId : null].filter(Boolean).join(' ') || undefined,
  )
</script>

<div class="field" data-error={error ? 'true' : undefined}>
  <label class="label" for={textareaId}>{label}</label>
  <textarea
    id={textareaId}
    {name}
    {placeholder}
    {disabled}
    {readonly}
    {required}
    {rows}
    bind:value
    class="control"
    aria-describedby={describedBy}
    aria-invalid={error ? 'true' : undefined}
    {oninput}
    aria-activedescendant={activedescendant}
    aria-controls={controls}
    bind:this={element}
    {onchange}
    {onkeydown}
    {onkeyup}
    {onclick}
  ></textarea>
  {#if hint}
    <p id={hintId} class="hint">{#if typeof hint === 'function'}{@render hint()}{:else}{hint}{/if}</p>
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
    min-height: calc(var(--btn-h) * 2);
    padding: var(--s-2) var(--s-3);
    border: 1px solid var(--line-strong);
    border-radius: var(--r-2);
    background: var(--surface);
    color: var(--ink);
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    resize: vertical;
    transition: border-color var(--motion-fast), background-color var(--motion-fast);
  }

  .control::placeholder {
    color: var(--ink-muted);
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
</style>
