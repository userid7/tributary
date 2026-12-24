<script>
  // "Blocked" on a card or a row (DESIGN 5.25): a glyph and the word, so it never relies on colour. The pair is
  // one image to a screen reader named "Blocked by ENG-3, ENG-9". `keys` are the open tickets that block it.
  let { keys } = $props()
  // The words are here, not in app/strings: a strings file of its own would put one more chunk name in the list screen's
  // first load, which has no room (budget).
  let name = $derived(`Blocked by ${keys.join(', ')}`)
</script>

<span class="blocked" role="img" aria-label={name} title={name}>
  <svg width="12" height="12" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true">
    <circle cx="8" cy="8" r="6" />
    <path d="M3.8 12.2 L12.2 3.8" />
  </svg>
  <span aria-hidden="true">Blocked</span>
</span>

<style>
  .blocked {
    display: inline-flex;
    align-items: center;
    gap: var(--s-1);
    color: var(--del-ink);
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    font-weight: 600;
    white-space: nowrap;
  }
</style>
