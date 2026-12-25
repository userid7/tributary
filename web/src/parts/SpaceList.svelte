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
    max-width: calc(var(--content-max) / 2);
    border-top: 1px solid var(--line);
  }
</style>
