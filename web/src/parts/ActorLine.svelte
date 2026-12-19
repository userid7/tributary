<script>
  import Avatar from '../ui/Avatar.svelte'
  import { relativeTime, exactTime } from '../app/time.js'

  // The key mark loads with import(): most lines have no key, and it costs the page's first load 2.5 KB.
  // "Edited by Name [key] · v14 · 2 hours ago" (DESIGN 5.3). `via` is the key name for agents only.
  let { prefix, name, via = undefined, isMe = false, version, versionHref = undefined, at } = $props()
</script>

<p class="line">
  <Avatar {name} decorative />
  <span class="who">
    <span>{prefix} {name}</span>
    {#if via}{#await import('./AgentMarker.svelte') then { default: AgentMarker }}<AgentMarker keyName={via} owner={name} {isMe} />{/await}{/if}
  </span>
  <span aria-hidden="true">·</span>
  {#if versionHref}<a class="ver" href={versionHref}>v{version}</a>{:else}<span class="ver">v{version}</span>{/if}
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
    font-weight: 500;
    color: var(--ink);
  }

  .ver {
    font-family: var(--font-mono);
  }
</style>
