<script module>
  // Filters that narrow the list: every key but the sort, and the default "open tickets" choice does not count.
  export const countActive = (f) =>
    Object.entries(f).filter(([k, v]) => v && k !== 'sort' && k !== 'order' && !(k === 'category' && v === 'open')).length
</script>

<script>
  import Button from '../ui/Button.svelte'
  import { sheet as t } from '../app/strings/filterSheet.js'

  // Under 800 px the filter row folds into one button that opens the same controls in a sheet (DESIGN 7).
  // `filters` is the address's object (for the count); `children` are the controls; `onclear` resets them.
  // `extra` sits beside the button (the ticket list's Select).
  let { filters, label, onclear = undefined, extra = undefined, children } = $props()

  let open = $state(false)
  let Dialog = $state(null)
  let count = $derived(countActive(filters))

  // The sheet is its own chunk: it loads on the first tap.
  function show() {
    open = true
    if (!Dialog) import('../ui/Dialog.svelte').then((m) => (Dialog = m.default))
  }
</script>

<div class="bar" role="search" aria-label={label}>
  <Button aria-haspopup="dialog" aria-expanded={open} onclick={show}>
    <span aria-hidden="true">{t.button}</span>
    {#if count > 0}<span class="count" aria-hidden="true">{count}</span>{/if}
    <span class="sr-only">{count > 0 ? t.buttonOn(count) : t.button}</span>
  </Button>
  {@render extra?.()}
</div>

{#if Dialog}
  <Dialog bind:open title={t.title} closeLabel={t.close}>
    <form class="sheet" onsubmit={(e) => e.preventDefault()}>{@render children?.()}</form>
    {#snippet footer()}
      <Button variant="ghost" disabled={count === 0 || !onclear} onclick={onclear}>{t.clearAll}</Button>
      <Button variant="primary" onclick={() => (open = false)}>{t.done}</Button>
    {/snippet}
  </Dialog>
{/if}

<style>
  .bar {
    display: flex;
    gap: var(--s-2);
  }

  .count {
    min-width: var(--badge-h);
    height: var(--badge-h);
    padding: 0 var(--s-1);
    border-radius: var(--r-2);
    background: var(--action);
    color: var(--on-action);
    font-size: var(--t-small);
    line-height: var(--badge-h);
    text-align: center;
  }

  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }

  /* Taller than the screen: the controls scroll between the sheet's title and its buttons. */
  .sheet {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
    max-height: calc(85dvh - var(--sheet-chrome));
    padding: var(--s-1);
    overflow-y: auto;
  }

  .sheet :global(.field) {
    width: 100%;
  }
</style>
