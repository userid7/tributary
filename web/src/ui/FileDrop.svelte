<script>
  let {
    label,
    hint = undefined,
    disabled = false,
    active = $bindable(false),
    variant = 'inline',
    onfiles = undefined,
    ondisabledrop = undefined,
    children = undefined,
  } = $props()

  let dragDepth = 0

  function hasFiles(event) {
    const dt = event.dataTransfer
    if (!dt) return false
    if (dt.files && dt.files.length > 0) return true
    return Array.from(dt.types ?? []).includes('Files')
  }

  function handleDragEnter(event) {
    if (!hasFiles(event)) return
    event.preventDefault()
    if (disabled) return
    event.stopPropagation() // a page-wide drop listener must not draw a second drop look
    dragDepth += 1
    active = true
  }

  function handleDragOver(event) {
    if (!hasFiles(event)) return
    event.preventDefault()
    if (disabled) return
    event.stopPropagation()
    if (event.dataTransfer) event.dataTransfer.dropEffect = 'copy'
    active = true
  }

  function handleDragLeave(event) {
    if (disabled) return
    if (!hasFiles(event) && !active) return
    event.stopPropagation()
    dragDepth = Math.max(0, dragDepth - 1)
    if (dragDepth === 0) active = false
  }

  function handleDrop(event) {
    const files = Array.from(event.dataTransfer?.files ?? [])
    if (!hasFiles(event) && files.length === 0) return
    event.preventDefault()
    event.stopPropagation()
    dragDepth = 0
    active = false
    if (files.length === 0) return
    if (disabled) {
      ondisabledrop?.(files, event)
      return
    }
    onfiles?.(files, event)
  }

  function handlePaste(event) {
    // The editor takes pasted files itself (it knows the cursor); do not ask twice.
    if (event.defaultPrevented) return
    const dt = event.clipboardData
    if (!dt) return
    let files = Array.from(dt.files ?? [])
    if (files.length === 0 && dt.items) {
      files = Array.from(dt.items)
        .filter((item) => item.kind === 'file')
        .map((item) => item.getAsFile())
        .filter(Boolean)
    }
    if (files.length === 0) return
    event.preventDefault()
    event.stopPropagation()
    if (disabled) {
      ondisabledrop?.(files, event)
      return
    }
    onfiles?.(files, event)
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="drop-region"
  data-variant={variant}
  data-active={active && !disabled ? 'true' : undefined}
  ondragenter={handleDragEnter}
  ondragover={handleDragOver}
  ondragleave={handleDragLeave}
  ondrop={handleDrop}
  onpaste={handlePaste}
>
  {#if active && !disabled}
    <div class="drop-banner" role="status" aria-live="polite">
      <p class="drop-title">{label}</p>
      {#if hint}
        <p class="drop-hint">{hint}</p>
      {/if}
    </div>
  {/if}
  {@render children?.()}
</div>

<style>
  .drop-region {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
  }

  .drop-banner {
    display: flex;
    flex-direction: column;
    gap: var(--s-1);
    padding: var(--s-4);
    border: 2px dashed var(--action);
    border-radius: var(--r-2);
    background: var(--sel-bg);
  }

  .drop-region[data-variant='overlay'] .drop-banner {
    position: absolute;
    inset: 0;
    z-index: 2;
    align-items: center;
    justify-content: center;
    text-align: center;
  }

  .drop-title {
    margin: 0;
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    font-weight: 600;
    color: var(--action);
  }

  .drop-hint {
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink);
  }
</style>
