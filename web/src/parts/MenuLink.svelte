<script>
  // A link that sits in a Menu (the page More menu's Download Markdown). Same look as MenuItem.
  let { href, download = undefined, children } = $props()
</script>

<a role="menuitem" tabindex="-1" class="item" {href} {download}>{@render children?.()}</a>

<style>
  .item {
    display: flex;
    align-items: center;
    width: 100%;
    min-height: var(--row-h);
    padding: var(--s-1) var(--s-3);
    border-radius: var(--r-2);
    color: var(--ink);
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    text-decoration: none;
    box-sizing: border-box;
  }

  .item:hover,
  .item:focus-visible {
    background: var(--hover);
  }

  .item:focus-visible {
    outline: 2px solid var(--action);
    outline-offset: -2px;
  }

  @media (pointer: coarse) {
    .item {
      min-height: var(--touch-target);
    }
  }
</style>
