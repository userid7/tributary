<script>
  // The status as a lozenge (DESIGN 5.25). The look follows the status category, so a custom
  // status name still reads right. Names over 16 characters are cut and keep the full name in title.
  let { name, category = 'todo' } = $props()

  const MAX = 16
  let cut = $derived(name.length > MAX ? `${name.slice(0, MAX - 1)}…` : name)
</script>

<span class="lozenge" data-category={category} title={name.length > MAX ? name : undefined}>
  <svg class="glyph" width="11" height="11" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
    {#if category === 'done'}
      <path d="M3 8.5 L6.5 12 L13 4.5" stroke-linecap="square" />
    {:else}
      <circle cx="8" cy="8" r="6" />
      {#if category === 'in_progress'}<path d="M8 2 A6 6 0 0 1 8 14 Z" fill="currentColor" stroke="none" />{/if}
    {/if}
  </svg>
  <span class="name">{cut}</span>
</span>

<style>
  .lozenge {
    display: inline-flex;
    align-items: center;
    gap: var(--s-1);
    height: var(--lozenge-h);
    padding: 0 var(--s-2);
    border-radius: var(--r-1);
    font-size: var(--t-small);
    line-height: 1;
    font-weight: 600;
    white-space: nowrap;
    background: var(--sunken);
    color: var(--ink-muted);
  }

  .lozenge[data-category='in_progress'] {
    background: var(--sel-bg);
    color: var(--action);
  }

  .lozenge[data-category='done'] {
    background: var(--ink-muted);
    color: var(--surface);
  }

  .glyph {
    flex-shrink: 0;
  }
</style>
