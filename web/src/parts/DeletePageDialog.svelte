<script>
  import Dialog from '../ui/Dialog.svelte'
  import Button from '../ui/Button.svelte'
  import FormAlert from '../ui/FormAlert.svelte'
  import { pushToast } from '../ui/toast.svelte.js'
  import { deleteDialog as t } from '../app/strings/trash.js'

  // `ondelete()` returns `{ ok: true }` or `{ ok: false, status, code, message }`.
  let {
    open = $bindable(false),
    page,
    pages = [],
    ondelete,
  } = $props()

  let alert = $state(undefined)
  let busy = $state(false)
  let wasOpen = false

  function countDescendants(nodes, rootId) {
    if (!nodes?.length || rootId === undefined || rootId === null) return 0
    const byParent = new Map()
    for (const n of nodes) {
      const pid = n.parent_id ?? null
      if (!byParent.has(pid)) byParent.set(pid, [])
      byParent.get(pid).push(n.id)
    }
    const seen = new Set([rootId])
    const queue = [rootId]
    let count = 0
    while (queue.length > 0) {
      const cur = queue.shift()
      for (const cid of byParent.get(cur) ?? []) {
        if (!seen.has(cid)) {
          seen.add(cid)
          count += 1
          queue.push(cid)
        }
      }
    }
    return count
  }

  let childCount = $derived(countDescendants(pages, page?.id))

  $effect(() => {
    if (open && !wasOpen) {
      wasOpen = true
      alert = undefined
      busy = false
    } else if (!open && wasOpen) {
      wasOpen = false
    }
  })

  async function confirm() {
    if (busy) return
    alert = undefined
    busy = true
    const res = await ondelete()
    busy = false
    if (res.ok) {
      open = false
      if (page?.title) pushToast({ message: t.moved(page.title) })
      return
    }
    alert = {
      title: t.failTitle,
      message: res.code === 'invalid' && res.message ? res.message : t.fail,
    }
  }
</script>

<Dialog bind:open title={t.title} closeLabel={t.close}>
  {#if alert}<FormAlert title={alert.title} message={alert.message} />{/if}
  <p class="message">{t.message(page?.title ?? '', childCount)}</p>
  {#snippet footer()}
    <Button variant="secondary" disabled={busy} onclick={() => (open = false)}>{t.cancel}</Button>
    <Button variant="destructive" loading={busy} onclick={confirm}>
      {busy ? t.busy : t.confirm}
    </Button>
  {/snippet}
</Dialog>

<style>
  .message {
    margin: 0;
    color: var(--ink);
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
  }
</style>
