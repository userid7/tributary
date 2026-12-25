<script>
  import { roles } from '../app/strings/spaces.js'

  // One space on Home: tile, name and your role (no key, DESIGN 7.1 S7). The whole row is a link.
  let { space } = $props()
</script>

<a class="row" href={`/s/${space.key}`}>
  <span class="tile" aria-hidden="true">{space.name.charAt(0).toUpperCase()}</span>
  <span class="name">{space.name}</span>
  <span class="role">{roles[space.role] ?? space.role}</span>
</a>

<style>
  .row {
    display: flex;
    align-items: center;
    gap: var(--s-3);
    min-height: var(--touch-target);
    padding: var(--row-pad-y) var(--row-pad-x);
    color: var(--ink);
    text-decoration: none;
    border-bottom: 1px solid var(--line);
  }

  .row:hover {
    background: var(--hover);
  }

  .row:focus-visible {
    outline: 2px solid var(--action);
    outline-offset: -2px;
  }

  .tile {
    flex: none;
    display: grid;
    place-items: center;
    width: var(--tile);
    height: var(--tile);
    border-radius: var(--r-2);
    background: var(--action);
    color: var(--on-action);
    font-weight: 700;
    font-size: var(--t-ui);
  }

  .name {
    font-weight: 600;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .role {
    margin-left: auto;
    font-size: var(--t-small);
    color: var(--ink-muted);
  }
</style>
