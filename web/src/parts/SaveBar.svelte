<script>
  // The form's main actions, stuck to the bottom of the screen at every width (DESIGN 7.1 P10).
  let { children } = $props()
</script>

<div class="save-bar">{@render children?.()}</div>

<style>
  .save-bar {
    position: sticky;
    bottom: 0;
    z-index: 2;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--control-gap);
    padding: var(--s-3) 0 calc(var(--s-3) + env(safe-area-inset-bottom));
    background: var(--surface);
    border-top: 1px solid var(--line);
  }

  /* A field focused near the bottom scrolls clear of the bar. */
  :global(html:has(.save-bar)) {
    scroll-padding-bottom: calc(var(--touch-target) + var(--s-6));
  }
</style>
