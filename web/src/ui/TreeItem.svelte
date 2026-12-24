<script>
  import Icon from './Icon.svelte'
  import TreeItem from './TreeItem.svelte'

  let {
    item,
    level = 1,
    selected = undefined,
    expanded = [],
    focusedId = undefined,
    shouldIgnoreClick = undefined,
    onactivate = undefined,
    ontoggle = undefined,
    onfocusitem = undefined,
  } = $props()

  const uid = $props.id()
  let labelId = $derived(`tree-label-${uid}`)

  let hasChildren = $derived(Boolean(item.children?.length))
  let isExpanded = $derived(
    hasChildren &&
      (Array.isArray(expanded)
        ? expanded.some((x) => String(x) === String(item.id))
        : Boolean(expanded?.has?.(item.id))),
  )
  let isSelected = $derived(selected !== undefined && String(selected) === String(item.id))
  let isFocused = $derived(focusedId !== undefined && String(focusedId) === String(item.id))

  function handleRowClick(event) {
    if (shouldIgnoreClick?.()) return
    if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey || event.button !== 0) return
    if (event.target.closest?.('.toggle')) return
    onactivate?.(item)
  }

  function handleToggleClick(event) {
    event.stopPropagation()
    onfocusitem?.(item.id)
    ontoggle?.(item)
  }
</script>

<li role="none" class="node">
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div
    role="treeitem"
    class="row"
    data-tree-id={item.id}
    data-nested={level > 1 ? 'true' : undefined}
    aria-level={level}
    aria-expanded={hasChildren ? (isExpanded ? 'true' : 'false') : undefined}
    aria-selected={isSelected ? 'true' : 'false'}
    aria-labelledby="{labelId} {labelId}t"
    tabindex={isFocused ? 0 : -1}
    onfocus={() => onfocusitem?.(item.id)}
    onclick={handleRowClick}
  >
    {#if hasChildren}
      <button
        type="button"
        class="toggle"
        tabindex="-1"
        aria-hidden="true"
        onclick={handleToggleClick}
      >
        <span class="chevron" data-expanded={isExpanded ? 'true' : undefined}>
          <Icon name="chevron" size={12} />
        </span>
      </button>
    {:else}
      <span class="spacer" aria-hidden="true"></span>
    {/if}

    {#if item.href}
      <a id={labelId} class="label" href={item.href} aria-current={isSelected ? 'page' : undefined} tabindex="-1">{item.label}</a>
    {:else}
      <span id={labelId} class="label">{item.label}</span>
    {/if}
    {#if item.tag}<span id="{labelId}t" class="tag">{item.tag}</span>{/if}
  </div>

  {#if hasChildren && isExpanded}
    <ul role="group" class="group">
      {#each item.children as child (child.id)}
        <TreeItem
          item={child}
          level={level + 1}
          {selected}
          {expanded}
          {focusedId}
          {shouldIgnoreClick}
          {onactivate}
          {ontoggle}
          {onfocusitem}
        />
      {/each}
    </ul>
  {/if}
</li>

<style>
  .node {
    list-style: none;
  }

  .row {
    position: relative;
    display: flex;
    align-items: center;
    gap: var(--s-1);
    height: var(--row-h);
    padding: 0 var(--s-2);
    border-radius: var(--r-2);
    color: var(--ink);
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    cursor: pointer;
    user-select: none;
    transition: background-color var(--motion-fast), color var(--motion-fast);
  }

  .row:hover:not([aria-selected='true']) {
    background: var(--hover);
  }

  .row[aria-selected='true'] {
    background: var(--sel-bg);
    color: var(--action);
    font-weight: 600;
  }

  .row[data-nested='true'][aria-selected='true']::before {
    content: '';
    position: absolute;
    left: calc(-1 * var(--s-2) - 1.5px);
    top: var(--s-1);
    bottom: var(--s-1);
    width: 2px;
    background: var(--action);
  }

  .row:focus-visible {
    outline: 2px solid var(--action);
    outline-offset: 2px;
  }

  .toggle {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: var(--s-4);
    height: var(--s-4);
    padding: 0;
    border: 0;
    border-radius: var(--r-1);
    background: transparent;
    color: var(--ink-muted);
    cursor: pointer;
    flex-shrink: 0;
  }

  .toggle:hover {
    color: var(--ink);
  }

  .spacer {
    display: inline-block;
    width: var(--s-4);
    flex-shrink: 0;
  }

  .chevron {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    transition: transform var(--motion-fast);
  }

  .chevron[data-expanded='true'] {
    transform: rotate(90deg);
  }

  .label {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: inherit;
    text-decoration: none;
  }

  .label:hover {
    color: inherit;
  }

  /* A label such as "Template": text and a border, so it is not colour alone. */
  .tag {
    flex-shrink: 0;
    padding: 0 var(--s-1);
    font-family: var(--font-mono);
    font-size: var(--t-small);
    font-weight: 400;
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
    border: 1px solid var(--line-strong);
    border-radius: var(--r-1);
  }

  .group {
    list-style: none;
    margin: 0 0 0 var(--s-3);
    padding: 0 0 0 var(--s-2);
    border-left: 1px solid var(--line);
    display: flex;
    flex-direction: column;
  }

  @media (pointer: coarse) {
    .row {
      min-height: var(--touch-target);
    }
  }
</style>
