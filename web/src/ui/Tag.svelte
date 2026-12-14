<script>
  let { text = undefined, mono = false, children = undefined } = $props()
</script>

<span class="tag" data-mono={mono ? 'true' : undefined}
  >{#if text !== undefined}{text}{:else}{@render children?.()}{/if}</span
>

<style>
  .tag {
    display: inline-flex;
    align-items: center;
    padding: 0 var(--s-2);
    font-family: var(--font-sans);
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
    background: var(--chrome);
    border: 1px solid var(--line-strong);
    border-radius: var(--r-1);
    white-space: nowrap;
  }

  .tag[data-mono='true'] {
    font-family: var(--font-mono);
  }
</style>
