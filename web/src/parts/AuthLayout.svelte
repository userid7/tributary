<script>
  // Sign-in column (DESIGN.md 5.14): no card, one column on the page surface.
  // `bar` drops the in-column wordmark: the screen shows its own app bar instead.
  let { title, children, help = undefined, tagline = undefined, bar = false } = $props()
</script>

<div class="page">
  <div class="column">
    {#if !bar}
      <p class="wordmark">Tributary</p>
      {#if tagline}<p class="tagline">{tagline}</p>{/if}
      <hr class="rule" />
    {/if}
    <h1 class="heading">{title}</h1>
    {@render children?.()}
    {#if help}
      <hr class="rule" />
      <p class="help">{help}</p>
    {/if}
  </div>
</div>

<style>
  .page {
    display: flex;
    justify-content: center;
    padding: var(--auth-top) var(--s-4) var(--s-6);
  }

  .column {
    width: 100%;
    max-width: var(--auth-w);
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
  }

  .wordmark {
    margin: 0;
    font-family: var(--font-wordmark);
    font-size: calc(var(--t-wordmark) * 1.52);
    line-height: var(--t-wordmark-lh);
    letter-spacing: var(--t-wordmark-ls);
    font-weight: 600;
  }

  .tagline {
    margin: calc(var(--s-3) * -1) 0 0;
    color: var(--ink-muted);
  }

  .rule {
    width: 100%;
    margin: 0;
    border: 0;
    border-top: 1px solid var(--line);
  }

  .heading {
    margin: 0;
    font-size: var(--t-h3);
    line-height: var(--t-h3-lh);
    letter-spacing: normal;
    font-weight: 600;
  }

  .help {
    margin: 0;
    color: var(--ink-muted);
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
  }

  @media (max-width: 639px) {
    .page {
      padding-top: var(--s-6);
    }
  }
</style>
