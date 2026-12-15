<script>
  let { headings = [], activeId = '', label = '', onselect = undefined } = $props()

  let items = $derived(
    (headings ?? []).filter(
      (h) => (h.level === 2 || h.level === 3) && typeof h.text === 'string' && h.text.trim() !== '',
    ),
  )

  let pickedId = $state('')
  let currentId = $derived(activeId || pickedId)

  $effect(() => {
    headings
    const hash = typeof location !== 'undefined' ? location.hash.slice(1) : ''
    let decoded = hash
    try {
      decoded = decodeURIComponent(hash)
    } catch {
      // keep raw
    }
    pickedId = items.some((h) => h.id === decoded) ? decoded : ''
  })

  function handleClick(id) {
    pickedId = id
    onselect?.(id)
  }
</script>

{#if items.length > 0}
  <nav class="on-this-page" aria-label={label}>
    <h2 class="heading">{label}</h2>
    <ul class="list">
      {#each items as item (item.id)}
        <li class="item" data-level={item.level}>
          <a
            class="link"
            href={`#${item.id}`}
            aria-current={currentId === item.id ? 'location' : undefined}
            onclick={() => handleClick(item.id)}
          >
            {item.text}
          </a>
        </li>
      {/each}
    </ul>
  </nav>
{/if}

<style>
  .on-this-page {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
  }

  .heading {
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    font-weight: 600;
    color: var(--ink-muted);
  }

  .list {
    margin: 0;
    padding: 0;
    list-style: none;
    border-left: 1px solid var(--line);
    display: flex;
    flex-direction: column;
  }

  .item {
    display: flex;
  }

  .link {
    display: block;
    width: 100%;
    padding: var(--s-1) var(--s-2) var(--s-1) var(--s-3);
    margin-left: -1px;
    border-left: 2px solid transparent;
    border-radius: 0 var(--r-1) var(--r-1) 0;
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    color: var(--ink-muted);
    text-decoration: none;
    overflow-wrap: anywhere;
    transition: background-color var(--motion-fast), color var(--motion-fast);
  }

  .item[data-level='3'] .link {
    padding-left: var(--s-5);
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
  }

  .link:hover {
    background: var(--hover);
    color: var(--ink);
  }

  .link[aria-current='location'] {
    border-left-color: var(--action);
    color: var(--action);
    font-weight: 600;
  }

  .link:focus-visible {
    outline: 2px solid var(--action);
    outline-offset: 2px;
  }

  @media (max-width: 639px), (pointer: coarse) {
    .link {
      min-height: var(--touch-target);
      display: flex;
      align-items: center;
    }
  }
</style>
