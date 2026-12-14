<script>
  import Button from './Button.svelte'

  let {
    title = undefined,
    cause,
    action = undefined,
    ...rest
  } = $props()
</script>

<div {...rest} class="empty-state">
  {#if title}
    <h3 class="title">{title}</h3>
  {/if}
  <p class="cause">{cause}</p>
  {#if action}
    {#if typeof action === 'string'}
      <p class="next">{action}</p>
    {:else}
      <Button
        variant={action.variant ?? 'secondary'}
        href={action.href}
        onclick={action.onclick}
      >
        {action.label}
      </Button>
    {/if}
  {/if}
</div>

<style>
  .empty-state {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--s-3);
    padding: var(--s-5);
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--r-2);
  }

  .title {
    margin: 0;
    font-size: var(--t-h4);
    line-height: var(--t-h4-lh);
    font-weight: 600;
    color: var(--ink);
  }

  .cause {
    margin: 0;
    max-width: 56ch;
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    color: var(--ink-muted);
  }

  .next {
    margin: 0;
    max-width: 56ch;
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    color: var(--ink);
  }
</style>
