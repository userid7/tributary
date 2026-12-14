<script>
  import Button from './Button.svelte'

  let {
    title = undefined,
    cause,
    action = undefined,
    ...rest
  } = $props()
</script>

<div {...rest} class="error-state" role="alert">
  <div class="header">
    <svg
      class="icon"
      width="16"
      height="16"
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      stroke-width="1.5"
      stroke-linecap="square"
      stroke-linejoin="miter"
      aria-hidden="true"
    >
      <path d="M8 2L14.5 13.5H1.5L8 2Z" />
      <path d="M8 6.5V9.5" />
      <path d="M8 11.5V11.8" />
    </svg>
    <div class="copy">
      {#if title}
        <h3 class="title">{title}</h3>
      {/if}
      <p class="cause">{cause}</p>
    </div>
  </div>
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
  .error-state {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--s-3);
    padding: var(--s-4);
    background: var(--del-bg);
    color: var(--del-ink);
    border: 1px solid var(--del-ink);
    border-radius: var(--r-2);
  }

  .header {
    display: flex;
    align-items: flex-start;
    gap: var(--s-2);
  }

  .icon {
    flex-shrink: 0;
    margin-top: calc(var(--s-1) / 2);
  }

  .copy {
    display: flex;
    flex-direction: column;
    gap: var(--s-1);
  }

  .title {
    margin: 0;
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    font-weight: 600;
    color: var(--del-ink);
  }

  .cause {
    margin: 0;
    max-width: 56ch;
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    color: var(--del-ink);
  }

  .next {
    margin: 0;
    max-width: 56ch;
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    color: var(--del-ink);
  }
</style>
