<script>
  import { onMount } from 'svelte'
  import Button from './Button.svelte'

  // `confirmVariant="primary"` is for a question that destroys nothing: the strip loses its red too.
  let { message, confirmLabel, cancelLabel = 'Cancel', confirmVariant = 'destructive', onConfirm, onCancel } = $props()

  let cancelBtn = $state(null)
  const origin = document.activeElement

  // Focus lands on Cancel, the safe choice for a destructive strip.
  onMount(() => {
    cancelBtn?.querySelector?.('button')?.focus()
    return () => {
      if (origin instanceof HTMLElement && origin.isConnected) origin.focus()
    }
  })

  function onkeydown(event) {
    if (event.key === 'Escape') {
      event.preventDefault()
      event.stopPropagation()
      onCancel?.()
    }
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div class="strip" role="group" aria-label={message} data-tone={confirmVariant} {onkeydown}>
  <p class="message">{message}</p>
  <div class="actions">
    <span bind:this={cancelBtn}><Button size="mini" onclick={() => onCancel?.()}>{cancelLabel}</Button></span>
    <Button variant={confirmVariant} size="mini" onclick={() => onConfirm?.()}>{confirmLabel}</Button>
  </div>
</div>

<style>
  .strip {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-3);
    padding: var(--s-3);
    background: var(--del-bg);
    color: var(--del-ink);
  }

  .strip[data-tone='primary'] {
    background: var(--chrome);
    color: var(--ink);
  }

  .message {
    margin: 0;
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
  }

  .actions {
    display: flex;
    gap: var(--s-2);
  }
</style>
