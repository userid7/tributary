<script>
  let { danger = false, disabled = false, onclick = undefined, children } = $props()
</script>

<button type="button" role="menuitem" tabindex="-1" class="item" data-danger={danger ? 'true' : undefined} {disabled} {onclick}>
  {@render children?.()}
</button>

<style>
  .item {
    display: flex;
    align-items: center;
    width: 100%;
    min-height: var(--row-h);
    padding: var(--s-1) var(--s-3);
    background: none;
    border: 0;
    border-radius: var(--r-2);
    color: var(--ink);
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    text-align: left;
    cursor: pointer;
  }

  .item:hover:not(:disabled),
  .item:focus-visible {
    background: var(--hover);
  }

  .item[data-danger='true'] {
    color: var(--del-ink);
  }

  .item[data-danger='true']:hover:not(:disabled),
  .item[data-danger='true']:focus-visible {
    background: var(--del-bg);
  }

  .item:focus-visible {
    outline: 2px solid var(--action);
    outline-offset: -2px;
  }

  .item:disabled {
    opacity: 0.55;
    cursor: not-allowed;
  }

  @media (pointer: coarse) {
    .item {
      min-height: var(--touch-target);
    }
  }
</style>
