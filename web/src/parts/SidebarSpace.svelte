<script>
  // Space header at the top of the sidebar (DESIGN 4.7): the space's first letter on a 32 px action tile,
  // its name and "Space · N pages". It links to the space home; a space switcher is not built yet.
  let { href, name, line, onclick = undefined } = $props()

  let letter = $derived((name ?? '').trim().charAt(0).toUpperCase() || '?')
</script>

<a class="space" {href} {onclick}>
  <span class="tile" aria-hidden="true">{letter}</span>
  <span class="text">
    <span class="name">{name}</span>
    <span class="line">{line}</span>
  </span>
</a>

<style>
  .space {
    display: flex;
    align-items: center;
    gap: var(--s-3);
    padding: var(--s-2);
    margin-bottom: var(--s-2);
    border-bottom: 1px solid var(--line);
    border-radius: var(--r-2) var(--r-2) 0 0;
    color: var(--ink);
    text-decoration: none;
  }

  .space:hover {
    background: var(--hover);
    color: var(--ink);
  }

  .space:focus-visible {
    outline: 2px solid var(--action);
    outline-offset: 2px;
  }

  .tile {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    width: var(--btn-h);
    height: var(--btn-h);
    border-radius: var(--r-2);
    background: var(--action);
    color: var(--on-action);
    font-size: var(--t-ui);
    font-weight: 700;
  }

  .text {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    font-weight: 600;
  }

  .line {
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
  }
</style>
