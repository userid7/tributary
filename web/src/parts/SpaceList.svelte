<script>
  import SpaceRow from './SpaceRow.svelte'

  let { spaces, label = 'Spaces' } = $props()
</script>

<ul class="list" aria-label={label}>
  {#each spaces as space (space.key)}
    <li><SpaceRow {space} /></li>
  {/each}
</ul>

<style>
  .list {
    list-style: none;
    margin: 0 calc(-1 * var(--row-pad-x));
    padding: 0;
    border-top: 1px solid var(--line);
  }

  /* On the phone the rows run from page edge to page edge, their text with them (DESIGN 4.3 E3). */
  @media (max-width: 639px) {
    .list {
      margin: 0;
      --row-pad-x: var(--s-0);
    }
  }
</style>
