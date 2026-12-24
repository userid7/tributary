<script>
  import Avatar from '../ui/Avatar.svelte'
  import { relativeTime, exactTime } from '../app/time.js'

  // "Edited by Name [key] · v14 · 2 hours ago" (DESIGN 5.3). `via` is the key name for agents only.
  let { prefix, name, via = undefined, isMe = false, version, versionHref = undefined, at } = $props()

  // The key mark loads only for a change made through a key, so most first loads never carry it.
  let Marker = $state(null)
  $effect(() => {
    if (via && !Marker) import('./AgentMarker.svelte').then((m) => (Marker = m.default))
  })
</script>

<p class="line">
  <Avatar {name} decorative />
  <span class="who">
    <span>{prefix} {name}</span>
    {#if via && Marker}<Marker keyName={via} owner={name} {isMe} />{/if}
  </span>
  <span aria-hidden="true">·</span>
  {#if versionHref}<a class="ver target-min" href={versionHref}>v{version}</a>{:else}<span class="ver">v{version}</span>{/if}
  <span aria-hidden="true">·</span>
  <time datetime={new Date(at * 1000).toISOString()} title={exactTime(at)}>{relativeTime(at)}</time>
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
