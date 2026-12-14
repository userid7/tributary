<script>
  let {
    label = 'Loading...',
    delay = 300,
    variant = 'text',
    rows = 3,
    ...rest
  } = $props()

  let visible = $state(false)

  $effect(() => {
    if (delay <= 0) {
      visible = true
      return
    }
    visible = false
    const timer = setTimeout(() => {
      visible = true
    }, delay)
    return () => clearTimeout(timer)
  })
</script>

{#if visible}
  <div {...rest} class="loading" data-variant={variant} role="status" aria-live="polite">
    {#if variant === 'rows'}
      <span class="label">{label}</span>
      <div class="rows" aria-hidden="true">
        {#each Array(rows) as _, i (i)}
          <div class="placeholder-row"></div>
        {/each}
      </div>
    {:else}
      <span class="dot" aria-hidden="true"></span>
      <span class="label">{label}</span>
    {/if}
  </div>
{/if}

<style>
  .loading {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    color: var(--ink-muted);
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
  }

  .loading[data-variant="rows"] {
    flex-direction: column;
    align-items: stretch;
    gap: var(--s-2);
  }

  .dot {
    width: var(--s-2);
    height: var(--s-2);
    border-radius: var(--r-1);
    background: var(--line-strong);
    flex-shrink: 0;
  }

  .label {
    color: var(--ink-muted);
  }

  .rows {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
  }

  .placeholder-row {
    height: var(--s-4);
    border-radius: var(--r-1);
    background: var(--sunken);
    border: 1px solid var(--line);
  }

  .placeholder-row:nth-child(3n) {
    width: 72%;
  }
</style>
