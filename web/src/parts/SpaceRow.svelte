<script>
  import { roles } from '../app/strings/spaces.js'

  // One space on Home: tile, name, key, and your role. The whole row is a link.
  let { space } = $props()
</script>

<a class="row" href={`/s/${space.key}`}>
  <span class="tile" aria-hidden="true">{space.name.charAt(0).toUpperCase()}</span>
  <span class="name">{space.name}</span>
  <span class="key">{space.key}</span>
  <span class="role">{roles[space.role] ?? space.role}</span>
</a>

<style>
  .row {
    display: flex;
    align-items: center;
    gap: var(--s-3);
    min-height: var(--touch-target);
    padding: var(--s-2) var(--s-3);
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

  .key {
    font-family: var(--font-mono);
    font-size: var(--t-small);
    color: var(--ink-muted);
  }

  .role {
    margin-left: auto;
    font-size: var(--t-small);
    color: var(--ink-muted);
  }
</style>
