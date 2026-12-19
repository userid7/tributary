<script>
  import Icon from '../ui/Icon.svelte'
  import { bell as t } from '../app/strings/inbox.js'

  // A link to the Inbox, not a popover (DESIGN 5.24). The badge shows only when `count` is above 0.
  let { href = '/inbox', count = 0, current = false } = $props()

  let label = $derived(t.label(count))
</script>

<a class="bell" {href} aria-label={label} title={label} aria-current={current ? 'page' : undefined}>
  <Icon name="bell" size={16} />
  {#if count > 0}<span class="badge" aria-hidden="true">{t.badge(count)}</span>{/if}
</a>

<style>
  .bell {
    position: relative;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: var(--btn-h);
    height: var(--btn-h);
    border-radius: var(--r-2);
    color: var(--ink-muted);
    text-decoration: none;
    transition:
      background-color var(--motion-fast),
      color var(--motion-fast);
  }

  .bell:hover,
  .bell[aria-current='page'] {
    background: var(--hover);
    color: var(--ink);
  }

  .bell:focus-visible {
    outline: 2px solid var(--action);
    outline-offset: 2px;
  }

  .badge {
    position: absolute;
    top: 0;
    right: 0;
    min-width: var(--badge-h);
    height: var(--badge-h);
    padding: 0 var(--s-1);
    box-sizing: border-box;
    border-radius: var(--r-1);
    background: var(--accent);
    color: var(--on-accent);
    font-size: var(--t-small);
    line-height: var(--badge-h);
    font-weight: 600;
    text-align: center;
  }

  @media (pointer: coarse) {
    .bell {
      width: var(--touch-target);
      height: var(--touch-target);
    }
  }
</style>
