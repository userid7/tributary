<script>
  import Icon from '../ui/Icon.svelte'
  import './sidebarIcons.js'

  // One sidebar row (DESIGN 4.7): a 16 px icon, the label, an optional muted note on the right.
  // The row for the current screen has the selected look and aria-current.
  let { href, icon, label, note = undefined, current = false, onclick = undefined } = $props()
</script>

<a class="link" {href} aria-current={current ? 'page' : undefined} {onclick}>
  <Icon name={icon} />
  <span class="label">{label}</span>
  {#if note}<span class="note">{note}</span>{/if}
</a>

<style>
  .link {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    height: var(--row-h);
    padding: 0 var(--s-2);
    border-radius: var(--r-2);
    color: var(--ink);
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    text-decoration: none;
    transition:
      background-color var(--motion-fast),
      color var(--motion-fast);
  }

  .link :global(.icon) {
    color: var(--ink-muted);
  }

  .link:hover {
    background: var(--hover);
    color: var(--ink);
  }

  .link[aria-current='page'],
  .link[aria-current='page']:hover {
    background: var(--sel-bg);
    color: var(--action);
    font-weight: 600;
  }

  .link[aria-current='page'] :global(.icon),
  .link[aria-current='page'] .note {
    color: var(--action);
  }

  .link:focus-visible {
    outline: 2px solid var(--action);
    outline-offset: 2px;
  }

  .label {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .note {
    font-size: var(--t-small);
    font-weight: 400;
    color: var(--ink-muted);
  }

  @media (pointer: coarse) {
    .link {
      min-height: var(--touch-target);
    }
  }
</style>
