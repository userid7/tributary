<script>
  let { text = undefined, children = undefined } = $props()
</script>

<kbd class="kbd">{#if text !== undefined}{text}{:else}{@render children?.()}{/if}</kbd>

<style>
  .kbd {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: var(--s-4);
    padding: var(--s-1);
    font-family: var(--font-mono);
    font-size: var(--t-small);
    line-height: 1;
    color: var(--ink-muted);
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--r-1);
    white-space: nowrap;
  }
</style>
