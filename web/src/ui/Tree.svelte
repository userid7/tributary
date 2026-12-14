<script>
  import TreeItem from './TreeItem.svelte'

  let {
    items = [],
    label,
    selected = $bindable(undefined),
    expanded = $bindable([]),
    onselect = undefined,
    ontoggle = undefined,
  } = $props()

  let treeEl = $state(null)
  let focusedId = $state(undefined)
  let suppressRowClick = false

  function isExpandedId(id) {
    if (Array.isArray(expanded)) {
      return expanded.some((x) => String(x) === String(id))
    }
    return Boolean(expanded?.has?.(id))
  }

  function setExpanded(item, next) {
    const currently = isExpandedId(item.id)
    if (currently === next) return
    const list = Array.isArray(expanded) ? expanded : [...(expanded ?? [])]
    expanded = next
      ? [...list, item.id]
      : list.filter((x) => String(x) !== String(item.id))
    ontoggle?.(item, next)
  }

  function toggleItem(item) {
    setExpanded(item, !isExpandedId(item.id))
  }

  function activateItem(item) {
    focusedId = item.id
    selected = item.id
    onselect?.(item)
  }

  function findNode(list, id, parentId = undefined) {
    for (const item of list) {
      if (String(item.id) === String(id)) {
        return { item, parentId }
      }
      if (item.children?.length) {
        const hit = findNode(item.children, id, item.id)
        if (hit) return hit
      }
    }
    return null
  }

  function visibleRows() {
    if (!treeEl) return []
    return [...treeEl.querySelectorAll('[role="treeitem"]')]
  }

  function focusRow(id) {
    focusedId = id
    const row = visibleRows().find((r) => r.dataset.treeId === String(id))
    row?.focus()
  }

  $effect(() => {
    const rows = visibleRows()
    if (rows.length === 0) {
      focusedId = undefined
      return
    }
    if (!rows.some((r) => r.dataset.treeId === String(focusedId))) {
      const selectedRow =
        selected !== undefined
          ? rows.find((r) => r.dataset.treeId === String(selected))
          : undefined
      focusedId = selectedRow ? selectedRow.dataset.treeId : rows[0].dataset.treeId
    }
  })

  function handleKeydown(event) {
    const rows = visibleRows()
    if (rows.length === 0) return

    const activeIndex = rows.indexOf(document.activeElement)
    const i =
      activeIndex !== -1
        ? activeIndex
        : Math.max(
            0,
            rows.findIndex((r) => r.dataset.treeId === String(focusedId)),
          )
    const currentRow = rows[i]
    const currentId = currentRow?.dataset.treeId
    if (currentId === undefined) return

    const node = findNode(items, currentId)
    if (!node) return

    if (event.key === 'ArrowDown') {
      if (i < rows.length - 1) {
        event.preventDefault()
        const nextRow = rows[i + 1]
        focusedId = nextRow.dataset.treeId
        nextRow.focus()
      }
    } else if (event.key === 'ArrowUp') {
      if (i > 0) {
        event.preventDefault()
        const prevRow = rows[i - 1]
        focusedId = prevRow.dataset.treeId
        prevRow.focus()
      }
    } else if (event.key === 'Home') {
      event.preventDefault()
      focusedId = rows[0].dataset.treeId
      rows[0].focus()
    } else if (event.key === 'End') {
      event.preventDefault()
      const lastRow = rows[rows.length - 1]
      focusedId = lastRow.dataset.treeId
      lastRow.focus()
    } else if (event.key === 'ArrowRight') {
      if (!node.item.children?.length) return
      event.preventDefault()
      if (!isExpandedId(node.item.id)) {
        setExpanded(node.item, true)
      } else {
        focusRow(node.item.children[0].id)
      }
    } else if (event.key === 'ArrowLeft') {
      if (node.item.children?.length && isExpandedId(node.item.id)) {
        event.preventDefault()
        setExpanded(node.item, false)
      } else if (node.parentId !== undefined) {
        event.preventDefault()
        focusRow(node.parentId)
      }
    } else if (event.key === 'Enter') {
      event.preventDefault()
      activateItem(node.item)
      const link = currentRow.querySelector('a')
      if (link) {
        suppressRowClick = true
        link.click()
        suppressRowClick = false
      }
    }
  }
</script>

<!-- svelte-ignore a11y_interactive_supports_focus -->
<ul
  bind:this={treeEl}
  role="tree"
  aria-label={label}
  class="tree"
  onkeydown={handleKeydown}
>
  {#each items as item (item.id)}
    <TreeItem
      {item}
      level={1}
      {selected}
      {expanded}
      {focusedId}
      shouldIgnoreClick={() => suppressRowClick}
      onactivate={activateItem}
      ontoggle={toggleItem}
      onfocusitem={(id) => (focusedId = id)}
    />
  {/each}
</ul>

<style>
  .tree {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
  }
</style>
