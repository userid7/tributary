<script>
  let {
    label,
    checked = $bindable(false),
    disabled = false,
    describedBy = undefined,
    onLabel = 'On',
    offLabel = 'Off',
    id = undefined,
    onchange = undefined,
  } = $props()

  const uid = $props.id()
  let switchId = $derived(id ?? `switch-${uid}`)
  let labelId = $derived(`${switchId}-label`)

  function toggle() {
    if (disabled) return
    checked = !checked
    onchange?.(checked)
  }

  function handleKeydown(event) {
    if (event.key === ' ') {
      event.preventDefault()
      toggle()
    }
  }
</script>

<div class="switch-field">
  <label id={labelId} class="label" for={switchId}>{label}</label>
  <div class="control-row">
    <button
      id={switchId}
      type="button"
      role="switch"
      class="switch"
      aria-labelledby={labelId}
      aria-checked={checked ? 'true' : 'false'}
      aria-describedby={describedBy}
      {disabled}
      onclick={toggle}
      onkeydown={handleKeydown}
    >
      <span class="thumb" aria-hidden="true"></span>
    </button>
    <span class="state" aria-hidden="true">{checked ? onLabel : offLabel}</span>
  </div>
</div>

<style>
  .switch-field {
    display: flex;
    flex-direction: column;
    gap: var(--s-1);
    align-items: flex-start;
  }

  .label {
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    font-weight: 600;
    color: var(--ink);
    cursor: pointer;
  }

  .control-row {
    display: inline-flex;
    align-items: center;
    gap: var(--s-2);
  }

  .switch {
    position: relative;
    display: inline-flex;
    align-items: center;
    width: calc(var(--s-6) + var(--s-2));
    height: var(--s-5);
    padding: var(--s-1);
    border: 1px solid var(--line-strong);
    border-radius: var(--r-1);
    background: var(--sunken);
    cursor: pointer;
    transition:
      background-color var(--motion-fast),
      border-color var(--motion-fast);
  }

  .switch:hover:not(:disabled) {
    background: var(--hover);
    border-color: var(--ink-muted);
  }

  .switch[aria-checked="true"] {
    background: var(--action);
    border-color: var(--action);
  }

  .switch[aria-checked="true"]:hover:not(:disabled) {
    background: var(--action-hover);
    border-color: var(--action-hover);
  }

  .switch:focus-visible {
    outline: 2px solid var(--action);
    outline-offset: 2px;
  }

  .switch:disabled {
    opacity: 0.55;
    cursor: not-allowed;
  }

  .thumb {
    display: block;
    height: 100%;
    aspect-ratio: 1;
    border-radius: calc(var(--r-1) / 2);
    background: var(--ink-muted);
    transition:
      transform var(--motion-fast),
      background-color var(--motion-fast);
  }

  .switch[aria-checked="true"] .thumb {
    background: var(--on-action);
    transform: translateX(var(--s-4));
  }

  .state {
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    color: var(--ink-muted);
  }

  .switch[aria-checked="true"] + .state {
    color: var(--ink);
    font-weight: 600;
  }

  @media (pointer: coarse) {
    .control-row {
      min-height: var(--touch-target);
    }

    /* 44 px tap area on the switch itself; the 40x24 track stays as drawn. */
    .switch::after {
      content: '';
      position: absolute;
      top: 50%;
      left: 50%;
      width: var(--touch-target);
      height: var(--touch-target);
      transform: translate(-50%, -50%);
    }
  }
</style>
