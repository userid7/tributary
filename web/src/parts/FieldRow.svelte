<script>
  import { fields as t } from '../app/strings/ticketView.js'

  // One row of the field panel (DESIGN 5.25): a label and a value. For editors the value is a button
  // that opens `editor` in the same place; Enter (commitOn "blur") or leaving the editor saves, a
  // select saves from its own change, Escape cancels. `saving` and `error` show beside and under it.
  let {
    label,
    canEdit = false,
    editing = false,
    saving = false,
    error = '',
    commitOn = 'blur',
    onedit = undefined,
    oncancel = undefined,
    oncommit = undefined,
    view,
    editor = undefined,
  } = $props()

  let box = $state(null)
  // The editor takes focus when it opens, so a keyboard user is not left on a button that is gone.
  // An editor still loading its list holds the focus itself and hands it on to the first control.
  $effect(() => {
    const node = box
    if (!editing || !node) return
    const take = () => {
      const first = node.querySelector('input, select, textarea, button')
      first?.focus()
      return Boolean(first)
    }
    if (take()) return
    node.focus()
    const seen = new MutationObserver(() => {
      if (document.activeElement !== node || take()) seen.disconnect()
    })
    seen.observe(node, { childList: true, subtree: true })
    return () => seen.disconnect()
  })

  // When the editor closes and took the focus with it, the row's button gets it back.
  let row = $state(null)
  let closing = false
  $effect(() => {
    if (editing) closing = true
    else if (closing && row) {
      closing = false
      if (document.activeElement === document.body) row.querySelector('button')?.focus({ preventScroll: true })
    }
  })

  function keydown(e) {
    if (e.key === 'Escape') {
      e.preventDefault()
      e.stopPropagation()
      oncancel?.()
    } else if (e.key === 'Enter' && commitOn === 'blur' && e.target.tagName === 'INPUT') {
      e.preventDefault()
      oncommit?.()
    }
  }

  function focusout(e) {
    if (e.currentTarget.contains(e.relatedTarget)) return
    if (commitOn === 'blur') oncommit?.()
    else oncancel?.()
  }
</script>

{#if editing && editor}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="editing" tabindex="-1" bind:this={box} onkeydown={keydown} onfocusout={focusout}>
    {@render editor()}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
  </div>
{:else}
  <div class="row" bind:this={row}>
    <dt class="label">{label}</dt>
    <dd class="value">
      {#if canEdit && onedit}
        <button type="button" class="edit" aria-label={t.edit(label)} onclick={onedit}>{@render view()}</button>
      {:else}
        {@render view()}
      {/if}
      {#if saving}<span class="saving" role="status">{t.saving}</span>{/if}
      {#if error}<p class="error" role="alert">{error}</p>{/if}
    </dd>
  </div>
{/if}

<style>
  .row {
    display: grid;
    grid-template-columns: var(--field-label-w) minmax(0, 1fr);
    gap: var(--s-2);
    align-items: start;
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
  }

  .label {
    margin: 0;
    padding: var(--s-1) 0;
    color: var(--ink-muted);
  }

  .value {
    margin: 0;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .value > :global(*:not(button):not(p):not(span.saving)) {
    padding: var(--s-1) 0;
  }

  .edit {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-2);
    width: 100%;
    min-height: var(--btn-h);
    padding: var(--s-1) var(--s-2);
    margin-left: calc(-1 * var(--s-2));
    border: 0;
    border-radius: var(--r-1);
    background: transparent;
    color: var(--ink);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  .edit:hover {
    background: var(--hover);
  }

  .edit:focus-visible {
    outline: 2px solid var(--action);
    outline-offset: 2px;
  }

  .editing {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
  }

  .saving {
    color: var(--ink-muted);
    font-size: var(--t-small);
  }

  .error {
    margin: var(--s-1) 0 0;
    color: var(--del-ink);
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
  }

  @media (max-width: 1023px) {
    .row {
      grid-template-columns: var(--field-label-w-phone) minmax(0, 1fr);
      align-items: center;
      min-height: var(--touch-target);
    }
  }

  @media (pointer: coarse) {
    .edit {
      min-height: var(--touch-target);
    }
  }
</style>
