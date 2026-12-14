<script>
  let {
    label,
    value,
    hint = undefined,
    mono = false,
    id = undefined,
    ...rest
  } = $props()

  const uid = $props.id()
  let fieldId = $derived(id ?? `readonly-${uid}`)
  let labelId = $derived(`${fieldId}-label`)
  let hintId = $derived(`${fieldId}-hint`)
</script>

<div class="field">
  <span id={labelId} class="label">{label}</span>
  <div
    {...rest}
    id={fieldId}
    class="value"
    data-mono={mono ? 'true' : undefined}
    aria-labelledby={labelId}
    aria-describedby={hint ? hintId : undefined}
  >
    {value}
  </div>
  {#if hint}
    <p id={hintId} class="hint">{hint}</p>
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

  .value {
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    color: var(--ink);
    word-break: break-word;
  }

  .value[data-mono="true"] {
    font-family: var(--font-mono);
    font-size: var(--t-code);
    line-height: var(--t-code-lh);
  }

  .hint {
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
  }
</style>
