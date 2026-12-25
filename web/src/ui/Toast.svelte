<script>
  import Button from './Button.svelte'

  let {
    message,
    action = undefined,
    dismissLabel = 'Dismiss',
    focus = false,
    onescape = undefined,
    onhold = undefined,
    ondismiss,
  } = $props()

  let root = $state(null)
  let over = false
  let inside = false
  const hold = () => onhold?.(over || inside)

  $effect(() => {
    if (focus) root?.querySelector('button')?.focus()
  })

  function onkeydown(e) {
    if (e.key !== 'Escape') return
    ondismiss()
    onescape?.()
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div
  class="toast"
  role="status"
  bind:this={root}
  {onkeydown}
  onpointerenter={() => ((over = true), hold())}
  onpointerleave={() => ((over = false), hold())}
  onfocusin={() => ((inside = true), hold())}
  onfocusout={() => ((inside = false), hold())}
>
  <span class="message">{message}</span>
  <div class="actions">
    {#if action}
      <Button variant="ghost" size="mini" onclick={action.onclick}>
        {action.label}
      </Button>
    {/if}
    <Button variant="ghost" size="mini" onclick={ondismiss}>
      {dismissLabel}
    </Button>
  </div>
</div>

<style>
  .toast {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-3);
    padding: var(--s-2) var(--s-3);
    background: var(--surface);
    color: var(--ink);
    border: 1px solid var(--line);
    border-radius: var(--r-3);
    box-shadow: var(--shadow-float);
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
  }

  .message {
    color: var(--ink);
  }

  .actions {
    display: flex;
    align-items: center;
    gap: var(--s-1);
    flex-shrink: 0;
  }
</style>
