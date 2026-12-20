<script>
  import Loading from '../ui/Loading.svelte'
  import ErrorState from '../ui/ErrorState.svelte'

  let {
    pages = [],
    currentId = undefined,
    value = $bindable(null),
    label,
    topLevelLabel,
    selfReason,
    childReason,
    status = 'ready',
    loadingLabel = '',
    emptyLabel = '',
    errorTitle = '',
    errorCause = '',
    retryLabel = '',
    onretry = undefined,
    onchange = undefined,
  } = $props()

  const uid = $props.id()
  let labelId = $derived(`tree-picker-label-${uid}`)
  let topLabelId = $derived(`tree-picker-top-${uid}`)

  let groupEl = $state(null)

  let blocked = $derived.by(() => {
    const map = new Map()
    if (currentId === undefined || currentId === null) return map
    map.set(currentId, selfReason)
    const childrenByParent = new Map()
    for (const p of pages) {
      const pid = p.parent_id ?? null
      if (!childrenByParent.has(pid)) childrenByParent.set(pid, [])
      childrenByParent.get(pid).push(p.id)
    }
    const queue = [...(childrenByParent.get(currentId) ?? [])]
    while (queue.length > 0) {
      const id = queue.shift()
      if (map.has(id)) continue
      map.set(id, childReason)
      for (const childId of childrenByParent.get(id) ?? []) {
        queue.push(childId)
      }
    }
    return map
  })

  let roots = $derived.by(() => {
    const byId = new Map()
    for (const n of pages) {
      byId.set(n.id, {
        id: n.id,
        parent_id: n.parent_id ?? null,
        position: n.position ?? 0,
        title: n.title,
        children: [],
      })
    }
    const top = []
    for (const item of byId.values()) {
      if (item.parent_id !== null && item.parent_id !== item.id && byId.has(item.parent_id)) {
        byId.get(item.parent_id).children.push(item)
      } else {
        top.push(item)
      }
    }
    const sortLevel = (list) => {
      list.sort((a, b) => a.position - b.position || a.id - b.id)
      for (const item of list) {
        if (item.children.length > 0) sortLevel(item.children)
      }
      return list
    }
    return sortLevel(top)
  })

  let valueDisabled = $derived(value !== null && blocked.has(value))
  let tabStopIsTop = $derived(value === null || valueDisabled || !pages.some((p) => p.id === value))

  function selectValue(next) {
    if (next !== null && blocked.has(next)) return
    if (value !== next) {
      value = next
      onchange?.(next)
    }
  }

  function handleKeydown(event) {
    if (!groupEl) return
    const radios = [...groupEl.querySelectorAll('[role="radio"]:not(:disabled)')]
    if (radios.length === 0) return

    const idx = radios.indexOf(document.activeElement)
    let nextIdx = -1
    if (event.key === 'ArrowDown' || event.key === 'ArrowRight') {
      nextIdx = idx === -1 ? 0 : (idx + 1) % radios.length
    } else if (event.key === 'ArrowUp' || event.key === 'ArrowLeft') {
      nextIdx = idx <= 0 ? radios.length - 1 : idx - 1
    } else if (event.key === 'Home') {
      nextIdx = 0
    } else if (event.key === 'End') {
      nextIdx = radios.length - 1
    }
    if (nextIdx === -1) return

    event.preventDefault()
    const target = radios[nextIdx]
    const raw = target.dataset.parentId
    const nextValue = raw === '' ? null : Number.parseInt(raw, 10)
    target.focus()
    selectValue(nextValue)
  }
</script>

{#snippet branch(nodes, nested)}
  <ul class={nested ? 'branch' : 'roots'}>
    {#each nodes as node (node.id)}
      {@const reason = blocked.get(node.id)}
      {@const disabled = reason !== undefined}
      {@const checked = value === node.id && !disabled}
      {@const titleId = `tp-${uid}-title-${node.id}`}
      {@const reasonId = `tp-${uid}-reason-${node.id}`}
      <li class="item">
        <button
          type="button"
          role="radio"
          class="option"
          data-parent-id={String(node.id)}
          aria-checked={checked ? 'true' : 'false'}
          aria-labelledby={titleId}
          aria-describedby={disabled ? reasonId : undefined}
          tabindex={checked ? 0 : -1}
          {disabled}
          onclick={() => selectValue(node.id)}
        >
          <span id={titleId} class="title">{node.title}</span>
          {#if reason}
            <span id={reasonId} class="reason">{reason}</span>
          {/if}
        </button>
        {#if node.children.length > 0}
          {@render branch(node.children, true)}
        {/if}
      </li>
    {/each}
  </ul>
{/snippet}

<div class="field">
  <span id={labelId} class="label">{label}</span>
  {#if status === 'loading' && pages.length === 0}
    <div class="box">
      <Loading variant="rows" rows={4} label={loadingLabel} />
    </div>
  {:else if status === 'error' && pages.length === 0}
    <div class="box">
      <ErrorState
        title={errorTitle}
        cause={errorCause}
        action={onretry ? { label: retryLabel, onclick: onretry } : undefined}
      />
    </div>
  {:else}
    <!-- svelte-ignore a11y_interactive_supports_focus -->
    <div
      bind:this={groupEl}
      class="picker"
      role="radiogroup"
      aria-labelledby={labelId}
      onkeydown={handleKeydown}
    >
      <button
        type="button"
        role="radio"
        class="option top"
        data-parent-id=""
        aria-checked={value === null ? 'true' : 'false'}
        aria-labelledby={topLabelId}
        tabindex={tabStopIsTop ? 0 : -1}
        onclick={() => selectValue(null)}
      >
        <span id={topLabelId} class="title">{topLevelLabel}</span>
      </button>
      {#if roots.length > 0}
        {@render branch(roots, false)}
      {:else if emptyLabel}
        <p class="empty">{emptyLabel}</p>
      {/if}
    </div>
  {/if}
</div>

<style>
  .field {
    display: flex;
    flex-direction: column;
    gap: var(--s-1);
  }

  .label {
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    font-weight: 600;
    color: var(--ink);
  }

  .box,
  .picker {
    border: 1px solid var(--line);
    border-radius: var(--r-2);
    background: var(--surface);
    padding: var(--s-2);
  }

  .picker {
    max-height: var(--picker-max-h);
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: var(--s-1);
  }

  .roots,
  .branch {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
  }

  .branch {
    margin-left: var(--s-3);
    padding-left: var(--s-2);
    border-left: 1px solid var(--line);
  }

  .item {
    display: flex;
    flex-direction: column;
  }

  .option {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-2);
    width: 100%;
    min-height: var(--row-h);
    padding: 0 var(--s-2);
    border: 1px solid transparent;
    border-radius: var(--r-1);
    background: transparent;
    color: var(--ink);
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    text-align: left;
    cursor: pointer;
    transition: background-color var(--motion-fast), border-color var(--motion-fast), color var(--motion-fast);
  }

  .option.top {
    font-weight: 600;
  }

  .option:hover:not(:disabled):not([aria-checked='true']) {
    background: var(--hover);
  }

  .option[aria-checked='true'] {
    background: var(--sel-bg);
    border-color: var(--sel-line);
    color: var(--action);
    font-weight: 600;
  }

  .option:focus-visible {
    outline: 2px solid var(--action);
    outline-offset: -2px;
  }

  .option:disabled {
    color: var(--ink-muted);
    opacity: 0.65;
    cursor: not-allowed;
  }

  .title {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .reason {
    flex-shrink: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    font-weight: 400;
    color: var(--ink-muted);
  }

  .empty {
    margin: var(--s-1) var(--s-2);
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
  }

  @media (pointer: coarse) {
    .option {
      min-height: var(--touch-target);
    }
  }
</style>
