<script>
  import Avatar from '../ui/Avatar.svelte'
  import { relativeTime, exactTime } from '../app/time.js'

  // "Edited by Name [key] · v14 · 2 hours ago" (DESIGN 5.3). `via` is the key name for agents only.
  // `compact` is the one-line form for lists: the prefix and version are for screen readers only, the time is short.
  let { prefix = undefined, name, via = undefined, isMe = false, version = undefined, versionHref = undefined, at, compact = false } = $props()

  // The key mark loads only for a change made through a key, so most first loads never carry it.
  let Marker = $state(null)
  $effect(() => {
    if (via && !Marker) import('./AgentMarker.svelte').then((m) => (Marker = m.default))
  })
</script>

<p class="line" data-compact={compact ? 'true' : undefined}>
  <Avatar {name} decorative />
  <span class="who">
    {#if compact}
      <span class="name">{#if prefix}<span class="sr">{`${prefix} `}</span>{/if}{name}</span>
    {:else}
      <span>{prefix} {name}</span>
    {/if}
    {#if via && Marker}<Marker keyName={via} owner={name} {isMe} />{/if}
  </span>
  <span aria-hidden="true">·</span>
  {#if versionHref}
    <a class="ver target-min" href={versionHref}>v{version}</a>
    <span aria-hidden="true">·</span>
  {:else if !compact}
    <span class="ver">v{version}</span>
    <span aria-hidden="true">·</span>
  {:else if version !== undefined}
    <span class="sr">, version {version}</span>
  {/if}
  <time datetime={new Date(at * 1000).toISOString()} title={exactTime(at)}>{relativeTime(at, { short: compact })}</time>
</p>

<style>
  .line {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-2);
    margin: 0;
    font-size: var(--t-small);
    color: var(--ink-muted);
  }

  .who {
    display: inline-flex;
    align-items: center;
    gap: var(--s-1);
    font-weight: 600;
    color: var(--ink);
  }

  /* One line: only the key name (inside the key mark) gives way. */
  .line[data-compact] {
    position: relative;
    flex-wrap: nowrap;
    min-width: 0;
    white-space: nowrap;
  }

  [data-compact] > :global(*),
  [data-compact] .name {
    flex-shrink: 0;
  }

  [data-compact] .who {
    flex: 0 1 auto;
    min-width: 0;
  }

  [data-compact] .who > :global(.wrap),
  [data-compact] .who :global(.mark) {
    min-width: 0;
  }

  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }

  .ver {
    font-family: var(--font-mono);
  }

  /* The version link is at least 24 px square (WCAG 2.5.8), 44 px for a finger. */
  a.ver {
    position: relative;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: var(--target-min);
    min-height: var(--target-min);
  }

  @media (pointer: coarse) {
    a.ver::after {
      content: '';
      position: absolute;
      top: 50%;
      left: 50%;
      width: var(--touch-target);
      height: var(--touch-target);
      transform: translate(-50%, -50%);
    }
  }
</style>
