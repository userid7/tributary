<script>
  // The rail's Watchers line, for example "You and 2 others" (DESIGN 5.5). Hidden when nobody watches.
  let { label, text = '' } = $props()
</script>

{#if text}
  <section class="watchers" aria-label={label}>
    <h2 class="heading">{label}</h2>
    <p class="text">{text}</p>
  </section>
{/if}

<style>
  .watchers {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
  }

  .heading {
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    font-weight: 600;
    color: var(--ink-muted);
  }

  .text {
    margin: 0;
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    color: var(--ink);
  }
</style>
