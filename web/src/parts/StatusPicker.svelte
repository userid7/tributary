<script>
  import { tick } from 'svelte'
  import StatusLozenge from './StatusLozenge.svelte'
  import Icon from '../ui/Icon.svelte'
  import { categories } from '../app/strings/tickets.js'
  import { fields as t } from '../app/strings/ticketView.js'

  // The interactive status lozenge (DESIGN 5.25): a button at button height with a chevron, opening a
  // menu of the space's statuses grouped by category, the current one checked. `pending` is the name
  // chosen and still saving; it shows at once and `onpick(id)` does the save.
  let { status, statuses = [], pending = undefined, onpick } = $props()

  const uid = $props.id()
  const menuId = `status-menu-${uid}`
  let open = $state(false)
  let root = $state(null)
  let menu = $state(null)

  let shown = $derived(pending ?? status)
  let groups = $derived(
    Object.keys(categories)
      .map((c) => ({ category: c, items: statuses.filter((s) => s.category === c) }))
      .filter((g) => g.items.length),
  )

  const items = () => [...(menu?.querySelectorAll('[role="menuitemradio"]') ?? [])]

  async function toggle() {
    open = !open
    if (open) {
      await tick()
      ;(items().find((b) => b.getAttribute('aria-checked') === 'true') ?? items()[0])?.focus()
    }
  }

  function close(refocus = true) {
    open = false
    if (refocus) root?.querySelector('button')?.focus()
  }

  function keydown(e) {
    if (e.key === 'Escape') {
      e.preventDefault()
      e.stopPropagation()
      close()
      return
    }
    const list = items()
    const i = list.indexOf(document.activeElement)
    const next = { ArrowDown: (i + 1) % list.length, ArrowUp: (i <= 0 ? list.length : i) - 1, Home: 0, End: list.length - 1 }[e.key]
    if (next !== undefined) {
      e.preventDefault()
      list[next]?.focus()
    } else if (e.key === 'Tab') close(false)
  }

  function pick(s) {
    close()
    if (s.id !== status.id) onpick(s.id)
  }

  $effect(() => {
    if (!open) return
    const outside = (e) => {
      if (root && !root.contains(e.target)) open = false
    }
    window.addEventListener('click', outside)
    return () => window.removeEventListener('click', outside)
  })
</script>

<span class="root" bind:this={root}>
  <button
    type="button"
    class="trigger"
    aria-haspopup="menu"
    aria-expanded={open}
    aria-controls={open ? menuId : undefined}
    aria-label={`${t.statusLabel}: ${pending ? t.statusSaving(shown.name) : shown.name}`}
    onclick={toggle}
  >
    <StatusLozenge name={shown.name} category={shown.category} />
    <Icon name="chevron" size={12} />
  </button>
  {#if open}
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <div class="menu" id={menuId} role="menu" aria-label={t.statusLabel} tabindex="-1" bind:this={menu} onkeydown={keydown}>
      {#each groups as g (g.category)}
        <div class="group" role="group" aria-label={categories[g.category]}>
          <p class="group-name" aria-hidden="true">{categories[g.category]}</p>
          {#each g.items as s (s.id)}
            <button type="button" role="menuitemradio" aria-checked={s.id === status.id} tabindex="-1" class="item" onclick={() => pick(s)}>
              <span class="mark" aria-hidden="true">{#if s.id === status.id}<Icon name="check" size={12} />{/if}</span>
              {s.name}
            </button>
          {/each}
        </div>
      {/each}
    </div>
  {/if}
</span>

<style>
  .root {
    position: relative;
    display: inline-block;
  }

  .trigger {
    display: inline-flex;
    align-items: center;
    gap: var(--s-1);
    height: var(--btn-h);
    padding: 0 var(--s-2) 0 0;
    border: 1px solid transparent;
    border-radius: var(--r-1);
    background: transparent;
    color: var(--ink-muted);
    cursor: pointer;
  }

  .trigger:hover {
    border-color: var(--line-strong);
  }

  .trigger:focus-visible {
    outline: 2px solid var(--action);
    outline-offset: 2px;
  }

  .trigger[aria-expanded='true'] {
    background: var(--hover);
  }

  .menu {
    position: absolute;
    z-index: 10;
    top: 100%;
    left: 0;
    min-width: var(--menu-min-w);
    margin-top: var(--s-1);
    padding: var(--s-1);
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--r-3);
    box-shadow: var(--shadow-float);
  }

  .group-name {
    margin: 0;
    padding: var(--s-1) var(--s-2);
    font-size: var(--t-small);
    color: var(--ink-muted);
    font-weight: 600;
  }

  .item {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    width: 100%;
    min-height: var(--row-h);
    padding: 0 var(--s-2);
    border: 0;
    border-radius: var(--r-2);
    background: transparent;
    color: var(--ink);
    font: inherit;
    font-size: var(--t-ui);
    text-align: left;
    cursor: pointer;
  }

  .item:hover,
  .item:focus-visible {
    background: var(--hover);
    outline: none;
  }

  .item:focus-visible {
    outline: 2px solid var(--action);
    outline-offset: -2px;
  }

  .mark {
    display: inline-flex;
    width: var(--glyph);
    color: var(--action);
  }

  @media (pointer: coarse) {
    .trigger,
    .item {
      min-height: var(--touch-target);
    }
  }
</style>
