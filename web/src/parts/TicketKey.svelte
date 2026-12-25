<script>
  import { key as t } from '../app/strings/tickets.js'

  // The key chip (DESIGN 5.25): Mono, muted on cards and rows; `strong` is the ticket view's own key.
  // With `href` it is a link; a `resolved` ticket gets a check after the key, so done never depends
  // on colour. `missing` is plain muted text for a key that is not there or not visible.
  let { ticketKey, href = undefined, strong = false, resolved = false, missing = false } = $props()
</script>

{#if missing}
  <span class="key" data-missing="true" title={t.missing}>{ticketKey}</span>
{:else if href}
  <a class="key" data-link="true" {href}
    >{ticketKey}{#if resolved}<svg class="check" width="12" height="12" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="square" role="img" aria-label={t.resolved}><path d="M3 8.5 L6.5 12 L13 4.5" /></svg>{/if}</a
  >
{:else}
  <span class="key" data-strong={strong ? 'true' : undefined}>{ticketKey}</span>
{/if}

<style>
  .key {
    display: inline-flex;
    align-items: center;
    gap: var(--s-1);
    font-family: var(--font-mono);
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
    white-space: nowrap;
  }

  .key[data-strong='true'] {
    color: var(--ink);
    font-weight: 600;
  }

  .key[data-link='true'] {
    color: var(--action);
    text-decoration: none;
  }

  .key[data-link='true']:hover {
    text-decoration: underline;
  }

  .key[data-link='true']:focus-visible {
    outline: 2px solid var(--action);
    outline-offset: 2px;
  }

  @media (pointer: coarse) {
    .key[data-link='true'] {
      position: relative;
    }

    .key[data-link='true']::after {
      content: '';
      position: absolute;
      top: 50%;
      left: 50%;
      width: max(100%, var(--touch-target));
      height: max(100%, var(--touch-target));
      transform: translate(-50%, -50%);
    }
  }

  .check {
    flex-shrink: 0;
  }
</style>
