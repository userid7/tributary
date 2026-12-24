<script>
  // The text a comment is on, shown above the comment or the comment box (DESIGN 5.24a).
  let { text, caption = undefined, children = undefined } = $props()
</script>

<blockquote class="quote">
  {#if caption}<span class="caption">{caption}</span>{/if}
  <span class="text">{text}</span>
  {@render children?.()}
</blockquote>

<style>
  .quote {
    display: flex;
    flex-direction: column;
    gap: var(--s-1);
    margin: 0;
    padding: var(--s-1) var(--s-3);
    border-left: 2px solid var(--accent);
    background: var(--sunken);
    border-radius: 0 var(--r-2) var(--r-2) 0;
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
  }

  .caption {
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
  }

  .text {
    display: -webkit-box;
    -webkit-line-clamp: 3;
    line-clamp: 3;
    -webkit-box-orient: vertical;
    overflow: hidden;
    overflow-wrap: anywhere;
    color: var(--ink);
  }
</style>
