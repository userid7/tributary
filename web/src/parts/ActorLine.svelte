<script>
  import Avatar from '../ui/Avatar.svelte'
  import Tag from '../ui/Tag.svelte'
  import { relativeTime, exactTime } from '../app/time.js'

  // "Edited by Name · via Client · v14 · 2 hours ago" (DESIGN 5.3). `viaLabel` is set for agents only.
  let { prefix, name, viaLabel = undefined, version, versionHref = undefined, at } = $props()
</script>

<p class="line">
  <Avatar {name} decorative />
  <span class="who">{prefix} {name}</span>
  {#if viaLabel}<span aria-hidden="true">·</span><Tag mono text={viaLabel} />{/if}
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
    font-weight: 500;
    color: var(--ink);
  }

  .ver {
    font-family: var(--font-mono);
  }
</style>
