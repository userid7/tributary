<script>
  import Avatar from './Avatar.svelte'

  let { names = [], max = 4, size = 24, label = undefined } = $props()

  let px = $derived(Number(size) === 30 ? 30 : 24)
  let limit = $derived(Math.max(0, Number(max) || 0))
  let visible = $derived(names.slice(0, limit))
  let overflow = $derived(Math.max(0, names.length - limit))
</script>

<div class="stack">
  <div class="avatars" aria-hidden="true">
    {#each visible as name, i (`${name}-${i}`)}
      <span class="item">
        <Avatar {name} size={px} decorative />
      </span>
    {/each}
    {#if overflow > 0}
      <span class="overflow" data-size={px}>+{overflow}</span>
    {/if}
  </div>
  <ul class="sr-only" aria-label={label}>
    {#each names as name, i (`${name}-${i}`)}
      <li>{name}</li>
    {/each}
  </ul>
</div>

<style>
  .stack {
    display: inline-flex;
    align-items: center;
  }

  .avatars {
    display: inline-flex;
    align-items: center;
  }

  .item {
    display: inline-flex;
  }

  .item + .item,
  .item + .overflow {
    margin-left: calc(var(--s-1) * -1);
  }

  .overflow {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    min-width: var(--avatar-sm);
    height: var(--avatar-sm);
    padding: 0 var(--s-1);
    background: var(--chrome);
    color: var(--ink-muted);
    border: 1px solid var(--line);
    border-radius: var(--r-2);
    font-size: var(--t-small);
    line-height: 1;
    font-weight: 600;
    user-select: none;
  }

  .overflow[data-size='30'] {
    min-width: var(--avatar-md);
    height: var(--avatar-md);
    font-size: var(--t-ui);
  }

  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    padding: 0;
    margin: -1px;
    overflow: hidden;
    clip: rect(0, 0, 0, 0);
    white-space: nowrap;
    border: 0;
  }
</style>
