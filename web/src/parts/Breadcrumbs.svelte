<script>
  // `items`: [{ label, href }] top-most first. The last one is the current place when it has no href.
  let { items, label } = $props()
</script>

<nav aria-label={label}>
  <ol class="list">
    {#each items as item, i (i)}
      <li class="item">
        {#if item.href}<a class="link" href={item.href}>{item.label}</a>{:else}<span aria-current="page">{item.label}</span>{/if}
        {#if i < items.length - 1}<span class="sep" aria-hidden="true">/</span>{/if}
      </li>
    {/each}
  </ol>
</nav>

<style>
  .list {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-2);
    margin: 0;
    padding: 0;
    list-style: none;
    font-size: var(--t-small);
    color: var(--ink-muted);
  }

  .item {
    display: flex;
    gap: var(--s-2);
    overflow-wrap: anywhere;
  }

  .link {
    color: var(--ink-muted);
  }

  .link:hover {
    color: var(--action);
  }

  .link:focus-visible {
    outline: 2px solid var(--action);
    outline-offset: 2px;
  }
</style>
