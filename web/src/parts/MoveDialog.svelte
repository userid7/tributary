<script>
  import Dialog from '../ui/Dialog.svelte'
  import Button from '../ui/Button.svelte'
  import Select from '../ui/Select.svelte'
  import FormAlert from '../ui/FormAlert.svelte'
  import TreePicker from './TreePicker.svelte'
  import { ancestorsOf, spaceInfo } from '../app/spaceTree.svelte.js'
  import { pushToast } from '../ui/toast.svelte.js'
  import { move as t } from '../app/strings/move.js'

  // `onmove(parentId, position)` answers `{ ok: true }` or `{ ok: false, status, message }`.
  let {
    open = $bindable(false),
    spaceKey,
    page,
    pages = [],
    treeStatus = 'ready',
    onretry = undefined,
    onmove,
  } = $props()

  let selectedParent = $state(null)
  let selectedPosition = $state('0')
  let alert = $state(undefined)
  let busy = $state(false)
  let wasOpen = false

  function siblingsOf(parentId, excludeId) {
    return pages
      .filter((n) => (n.parent_id ?? null) === parentId && n.id !== excludeId)
      .sort((a, b) => (a.position ?? 0) - (b.position ?? 0) || a.id - b.id)
  }

  function currentPositionFor(parentId) {
    const all = pages
      .filter((n) => (n.parent_id ?? null) === parentId)
      .sort((a, b) => (a.position ?? 0) - (b.position ?? 0) || a.id - b.id)
    const idx = all.findIndex((n) => n.id === page?.id)
    return idx >= 0 ? String(idx) : '0'
  }

  $effect(() => {
    if (open && !wasOpen) {
      wasOpen = true
      const initialParent = page?.parent_id ?? null
      selectedParent = initialParent
      selectedPosition = currentPositionFor(initialParent)
      alert = undefined
      busy = false
    } else if (!open && wasOpen) {
      wasOpen = false
    }
  })

  function handleParentChange(nextParent) {
    selectedParent = nextParent
    if (nextParent === (page?.parent_id ?? null)) {
      selectedPosition = currentPositionFor(nextParent)
    } else {
      selectedPosition = String(siblingsOf(nextParent, page?.id).length)
    }
  }

  let targetSiblings = $derived(siblingsOf(selectedParent, page?.id))

  let positionOptions = $derived([
    { value: '0', label: t.first },
    ...targetSiblings.map((s, idx) => ({
      value: String(idx + 1),
      label: t.after(s.title),
    })),
  ])

  let previewPath = $derived.by(() => {
    const byId = new Map(pages.map((n) => [n.id, n]))
    const segments = [spaceInfo(spaceKey)?.name ?? spaceKey]
    if (selectedParent !== null && byId.has(selectedParent)) {
      for (const aid of ancestorsOf(pages, selectedParent)) {
        const node = byId.get(aid)
        if (node) segments.push(node.title)
      }
      segments.push(byId.get(selectedParent).title)
    }
    if (page?.title) segments.push(page.title)
    const pos = Number.parseInt(selectedPosition, 10)
    const note =
      pos > 0 && targetSiblings[pos - 1]
        ? t.afterNote(targetSiblings[pos - 1].title)
        : t.firstNote
    return `${segments.join(' / ')} (${note})`
  })

  let ready = $derived(treeStatus === 'ready' || pages.length > 0)

  async function submit(event) {
    event.preventDefault()
    if (busy || !ready) return
    alert = undefined
    busy = true
    const pos = Number.parseInt(selectedPosition, 10)
    const res = await onmove(selectedParent, Number.isNaN(pos) ? 0 : pos)
    busy = false
    if (res.ok) {
      open = false
      if (page?.title) pushToast({ message: t.moved(page.title) })
      return
    }
    if (res.status === 422 && res.message) {
      alert = { title: t.refusedTitle, message: res.message }
    } else {
      alert = { title: t.failTitle, message: t.fail }
    }
  }
</script>

<Dialog bind:open title={t.title} closeLabel={t.close}>
  <form class="form" onsubmit={submit} novalidate>
    {#if alert}<FormAlert title={alert.title} message={alert.message} />{/if}
    <TreePicker
      {pages}
      currentId={page?.id}
      bind:value={selectedParent}
      label={t.parentLabel}
      topLevelLabel={t.topLevel}
      selfReason={t.selfReason}
      childReason={t.childReason}
      status={treeStatus}
      loadingLabel={t.loadingTree}
      emptyLabel={t.treeEmpty}
      errorTitle={t.treeErrorTitle}
      errorCause={t.treeError}
      retryLabel={t.retry}
      {onretry}
      onchange={handleParentChange}
    />
    {#if ready}
      <Select
        label={t.positionLabel}
        name="position"
        options={positionOptions}
        value={selectedPosition}
        onchange={(e) => (selectedPosition = e.currentTarget.value)}
      />
      <div class="preview" aria-live="polite">
        <span class="preview-label">{t.newPlace}</span>
        <span class="preview-path">{previewPath}</span>
      </div>
    {/if}
    <div class="actions">
      <Button variant="ghost" onclick={() => (open = false)}>{t.cancel}</Button>
      <Button type="submit" variant="primary" loading={busy} disabled={!ready}>
        {busy ? t.busy : t.submit}
      </Button>
    </div>
  </form>
</Dialog>

<style>
  .form {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
  }

  .preview {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-1) var(--s-2);
    padding: var(--s-2) var(--s-3);
    background: var(--chrome);
    border: 1px solid var(--line);
    border-radius: var(--r-2);
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
  }

  .preview-label {
    font-weight: 600;
    color: var(--ink-muted);
  }

  .preview-path {
    color: var(--ink);
    overflow-wrap: anywhere;
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    gap: var(--s-2);
  }
</style>
