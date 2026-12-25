<script>
  let {
    items,
    current,
    label,
    backHref = undefined,
    backLabel = undefined,
  } = $props()
</script>

<nav class="nav" aria-label={label}>
  <div class="items">
    {#each items as item (item.id)}
      <a class="item" href={item.href} aria-current={item.id === current ? 'page' : undefined}>
        {item.label}
      </a>
    {/each}
  </div>
  {#if backHref && backLabel}
    <a class="back" href={backHref}>{backLabel}</a>
  {/if}
</nav>

<style>
  .nav {
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    gap: var(--s-4);
    width: var(--sidebar-w);
    flex-shrink: 0;
    padding: var(--page-top) var(--s-3);
    background: var(--chrome);
    border-right: 1px solid var(--line);
  }

  .items {
    display: flex;
    flex-direction: column;
    gap: var(--s-1);
  }

  .item,
  .back {
    display: flex;
    align-items: center;
    min-height: var(--row-h);
    padding: 0 var(--s-3);
    border-radius: var(--r-1);
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    color: var(--ink);
    text-decoration: none;
    white-space: nowrap;
  }

  .item:hover,
  .back:hover {
    background: var(--hover);
    color: var(--ink);
  }

  .item[aria-current="page"] {
    background: var(--sel-bg);
    color: var(--action);
    font-weight: 600;
  }

  .back {
    color: var(--ink-muted);
    border-top: 1px solid var(--line);
    padding-top: var(--s-3);
    border-radius: 0;
  }

  @media (max-width: 859px) {
    .nav {
      flex-direction: row;
      align-items: center;
      width: auto;
      padding: 0 var(--page-x);
      border-right: 0;
      border-bottom: 1px solid var(--line);
      overflow-x: auto;
    }

    .items {
      flex-direction: row;
      gap: var(--s-2);
      margin-left: calc(-1 * var(--s-2));
    }

    .item,
    .back {
      min-height: var(--touch-target);
      padding: 0 var(--s-2);
      border-top: 0;
      border-radius: 0;
      border-bottom: 2px solid transparent;
    }

    .item[aria-current="page"] {
      background: transparent;
      border-bottom-color: var(--action);
    }
  }
</style>
