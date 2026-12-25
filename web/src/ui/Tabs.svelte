<script>
  // items: [{ id, label, href? }]. links mode: <a aria-current>. panels mode: ARIA tabs, panel snippet gets the current id.
  let { items, current = $bindable(), mode = 'links', label, onchange = undefined, panel = undefined } = $props()

  const uid = $props.id()
  const tabId = (id) => `tab-${uid}-${id}`
  const panelId = `tabpanel-${uid}`
  let listEl = $state(null)

  function select(id) {
    current = id
    onchange?.(id)
  }

  function onkeydown(event) {
    const i = items.findIndex((t) => t.id === current)
    const last = items.length - 1
    const next = {
      ArrowRight: i === last ? 0 : i + 1,
      ArrowLeft: i === 0 ? last : i - 1,
      Home: 0,
      End: last,
    }[event.key]
    if (next === undefined) return
    event.preventDefault()
    select(items[next].id)
    listEl.querySelectorAll('[role="tab"]')[next]?.focus()
  }
</script>

{#if mode === 'panels'}
  <!-- svelte-ignore a11y_interactive_supports_focus -->
  <div class="tabs" role="tablist" aria-label={label} bind:this={listEl} {onkeydown}>
    {#each items as item (item.id)}
      <button
        type="button"
        role="tab"
        class="tab"
        id={tabId(item.id)}
        aria-selected={item.id === current}
        aria-controls={panelId}
        tabindex={item.id === current ? 0 : -1}
        onclick={() => select(item.id)}
      >
        {item.label}
      </button>
    {/each}
  </div>
  <div role="tabpanel" id={panelId} aria-labelledby={tabId(current)} tabindex="0" class="panel">
    {@render panel?.(current)}
  </div>
{:else}
  <nav class="tabs" aria-label={label}>
    {#each items as item (item.id)}
      <a class="tab" href={item.href} aria-current={item.id === current ? 'page' : undefined}>
        {item.label}
      </a>
    {/each}
  </nav>
{/if}

<style>
  .tabs {
    display: flex;
    gap: var(--s-4);
    overflow-x: auto;
    /* No visible scrollbar (DESIGN 7.1 S11): the cut-off last tab is the cue. */
    scrollbar-width: none;
    /* Inset, not a border: a border sits outside the scroll box, and tabs overlapping it made a 1px scroll. */
    box-shadow: inset 0 -1px 0 var(--line);
  }

  .tabs::-webkit-scrollbar {
    display: none;
  }

  .tab {
    flex: none;
    display: inline-flex;
    align-items: center;
    min-height: calc(var(--btn-h) + 2px);
    padding: var(--s-1) 0;
    background: none;
    border: 0;
    border-bottom: 2px solid transparent;
    color: var(--ink-muted);
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    font-weight: 600;
    text-decoration: none;
    cursor: pointer;
  }

  .tab:hover {
    color: var(--ink);
  }

  .tab[aria-selected='true'],
  .tab[aria-current='page'] {
    color: var(--action);
    font-weight: 600;
    border-bottom-color: var(--action);
  }

  .panel {
    padding-top: var(--s-4);
  }

  @media (pointer: coarse) {
    .tab {
      min-width: var(--touch-target);
      min-height: var(--touch-target);
      justify-content: center;
    }
  }
</style>
