<script>
  import Button from './Button.svelte'

  let {
    message,
    action = undefined,
    dismissLabel = 'Dismiss',
    ondismiss,
  } = $props()
</script>

<div class="toast" role="status">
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
