<script>
  import { spaceInfo } from '../app/spaceTree.svelte.js'

  // `items`: [{ label, href }] top-most first. The last one is the current place when it has no href.
  // A `space` item has the space's key as its label: the crumb shows the space's name once it is known (the
  // tab title asks for it on every space route), so people see "Engineering", not "ENG". The key is
  // nowhere: a tooltip cost every ticket screen's first load bytes it does not have.
  let { items, label } = $props()
</script>

<nav aria-label={label}>
  <ol class="list">
    {#each items as item}
      <li class="item">
        {#if item.href}<a class="link" href={item.href}>{(item.space && spaceInfo(item.label)?.name) || item.label}</a>{:else}<span aria-current="page">{item.label}</span>{/if}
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

  /* The separator is drawn here, not in the markup (it saves the first load a few bytes); the empty alt text keeps it out of screen readers. */
  .item:not(:last-child)::after {
    content: '/' / '';
  }

  .link {
    color: var(--ink-muted);
  }

  @media (pointer: coarse) {
    .link {
      position: relative;
    }

    .link::after {
      content: '';
      position: absolute;
      top: 50%;
      left: 50%;
      width: max(100%, var(--touch-target));
      height: max(100%, var(--touch-target));
      transform: translate(-50%, -50%);
    }
  }

  /* Under 1024 px the space bar names the space, so the first crumb (the space) goes (DESIGN 7.1 P1). */
  @media (max-width: 1023px) {
    .item:first-child:not(:only-child) {
      display: none;
    }
  }

  .link:hover {
    color: var(--action);
  }
</style>
