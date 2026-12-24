<script>
  import Icon from './Icon.svelte'
  import Kbd from './Kbd.svelte'

  let {
    label,
    value = $bindable(''),
    placeholder = undefined,
    shortcut = '/',
    id = undefined,
    name = undefined,
    disabled = false,
    oninput = undefined,
    onsubmit = undefined,
  } = $props()

  const uid = $props.id()
  let inputId = $derived(id ?? `search-${uid}`)
  let inputEl = $state(null)

  export function focus() {
    inputEl?.focus()
  }

  function handleKeydown(event) {
    if (event.key === 'Enter') {
      event.preventDefault()
      onsubmit?.(value)
    } else if (event.key === 'Escape' && value !== '') {
      event.preventDefault()
      value = ''
      event.currentTarget.value = ''
      oninput?.(event)
    }
  }
</script>

<div class="search" data-disabled={disabled ? 'true' : undefined}>
  <label class="sr-only" for={inputId}>{label}</label>
  <span class="lead" aria-hidden="true">
    <Icon name="search" size={14} />
  </span>
  <input
    bind:this={inputEl}
    id={inputId}
    {name}
    type="search"
    {placeholder}
    {disabled}
    bind:value
    class="control"
    {oninput}
    onkeydown={handleKeydown}
  />
  {#if shortcut}
    <span class="hint" aria-hidden="true">
      <Kbd text={shortcut} />
    </span>
  {/if}
</div>

<style>
  .search {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    width: 100%;
    height: var(--btn-h);
    padding: 0 var(--s-2) 0 var(--s-3);
    background: var(--sunken);
    border: 1px solid var(--line);
    border-radius: var(--r-2);
    color: var(--ink);
    transition: border-color var(--motion-fast), background-color var(--motion-fast);
  }

  .search:hover:not([data-disabled='true']) {
    border-color: var(--ink-muted);
  }

  .search:has(.control:focus-visible) {
    outline: 2px solid var(--action);
    outline-offset: 2px;
  }

  .search[data-disabled='true'] {
    background: var(--sunken);
    color: var(--ink-muted);
    opacity: 0.7;
    cursor: not-allowed;
  }

  .lead {
    display: inline-flex;
    align-items: center;
    color: var(--ink-muted);
    flex-shrink: 0;
  }

  .control {
    flex: 1;
    min-width: 0;
    height: 100%;
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--ink);
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
  }

  .control::placeholder {
    color: var(--ink-muted);
  }

  /* A field too narrow for its whole placeholder shows none, never a cut one ("Search pag"); the icon and the
     label still say what it is. 10rem leaves room for "Search pages", the icon and the shortcut hint. */
  .search {
    container-type: inline-size;
  }

  @container (max-width: 10rem) {
    .control::placeholder {
      color: transparent;
    }
  }

  .control:focus-visible {
    outline: none;
  }

  .control:disabled {
    cursor: not-allowed;
  }

  .control::-webkit-search-cancel-button {
    -webkit-appearance: none;
  }

  .hint {
    display: inline-flex;
    align-items: center;
    flex-shrink: 0;
  }

  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    padding: 0;
    margin: -1px;
    overflow: hidden;
    clip: rect(0, 0, 0, 0);
    white-space: nowrap;
    border: 0;
  }

  @media (pointer: coarse) {
    .search {
      min-height: var(--touch-target);
    }
  }
</style>
