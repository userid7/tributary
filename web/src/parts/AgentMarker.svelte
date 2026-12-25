<script>
  import Icon from '../ui/Icon.svelte'
  import { agentMarker as t } from '../app/strings/agentMarker.js'

  let {
    keyName,
    owner = undefined,
    isMe = false,
    client = undefined,
    id = undefined,
    // The key's name shows beside the icon ("via Claude Code"); tight rows (the audit table, file rows) keep the icon alone.
    compact = false,
  } = $props()

  let root = $state(null)
  let pinned = $state(false)
  let hovered = $state(false)
  let focused = $state(false)
  let dismissed = $state(false)

  let open = $derived(pinned || ((hovered || focused) && !dismissed))
  let ariaLabel = $derived(t.label(keyName, owner, isMe, client))

  function toggle() {
    if (pinned) {
      pinned = false
      dismissed = true
    } else {
      pinned = true
      dismissed = false
    }
  }

  $effect(() => {
    if (!open) return
    const onKey = (e) => {
      if (e.key === 'Escape') {
        pinned = false
        dismissed = true
      }
    }
    const onClick = (e) => {
      if (pinned && root && !root.contains(e.target)) {
        pinned = false
      }
    }
    document.addEventListener('keydown', onKey)
    document.addEventListener('click', onClick)
    return () => {
      document.removeEventListener('keydown', onKey)
      document.removeEventListener('click', onClick)
    }
  })
</script>

<span class="wrap" bind:this={root}>
  <button
    {id}
    type="button"
    class="mark target-min"
    aria-label={ariaLabel}
    aria-pressed={pinned}
    data-open={open ? 'true' : undefined}
    data-dismissed={dismissed ? 'true' : undefined}
    onclick={toggle}
    onmouseenter={() => {
      hovered = true
      dismissed = false
    }}
    onmouseleave={() => {
      hovered = false
      dismissed = false
    }}
    onfocus={() => {
      focused = true
      dismissed = false
    }}
    onblur={() => {
      focused = false
      pinned = false
      dismissed = false
    }}
  >
    <Icon name="key" size={14} />
    {#if !compact}<span class="via" aria-hidden="true">{t.via(keyName)}</span>{/if}
  </button>
  <span class="tip" aria-hidden="true">
    <span>
      {t.madeBy}
      <span class="key">{keyName}</span>
      {isMe ? t.withYourKey : owner ? t.withOwnerKey(owner) : t.withKey}
    </span>
    {#if client}
      <span class="client">
        {t.agentPrefix} <span class="mono">{client}</span>{t.agentSuffix}
      </span>
    {/if}
  </span>
</span>

<style>
  .wrap {
    position: relative;
    display: inline-flex;
    align-items: center;
    vertical-align: middle;
  }

  .mark {
    position: relative;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: var(--s-1);
    min-width: var(--key-mark);
    min-height: var(--key-mark);
    padding: 0 var(--s-1);
    font: 400 var(--t-small) var(--font-sans);
    text-align: left;
    border: 0;
    border-radius: var(--r-1);
    background: transparent;
    color: var(--ink-muted);
    cursor: pointer;
    transition:
      background-color var(--motion-fast),
      color var(--motion-fast);
  }

  .mark > :global(svg) {
    flex-shrink: 0;
  }

  .via {
    min-width: 4ch;
    max-width: var(--key-name-max);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .mark:hover,
  .mark[data-open='true'] {
    background: var(--hover);
    color: var(--ink);
  }

  @media (pointer: coarse) {
    .mark::after {
      content: '';
      position: absolute;
      top: 50%;
      left: 50%;
      width: var(--touch-target);
      height: var(--touch-target);
      transform: translate(-50%, -50%);
    }
  }

  .tip {
    position: absolute;
    top: calc(100% + var(--s-1));
    left: 0;
    z-index: 40;
    display: none;
    flex-direction: column;
    gap: var(--s-1);
    width: max-content;
    max-width: var(--tip-w);
    padding: var(--s-2) var(--s-3);
    background: var(--surface);
    color: var(--ink);
    border: 1px solid var(--line);
    border-radius: var(--r-2);
    box-shadow: var(--shadow-float);
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    font-weight: 400;
    text-align: left;
    white-space: normal;
    pointer-events: none;
  }

  .mark:hover:not([data-dismissed='true']) + .tip,
  .mark:focus-visible:not([data-dismissed='true']) + .tip,
  .mark[data-open='true'] + .tip {
    display: flex;
  }

  .mono {
    font-family: var(--font-mono);
    overflow-wrap: anywhere;
  }

  .key {
    font-weight: 600;
    overflow-wrap: anywhere;
  }

  .client {
    color: var(--ink-muted);
  }

  @media (max-width: 639px) {
    .tip {
      max-width: var(--tip-w-mobile);
    }
  }
</style>
