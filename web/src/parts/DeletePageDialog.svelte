<script>
  import Dialog from '../ui/Dialog.svelte'
  import Button from '../ui/Button.svelte'
  import FormAlert from '../ui/FormAlert.svelte'
  import { pushToast, dismissToast } from '../ui/toast.svelte.js'
  import { deleteDialog as t } from '../app/strings/trash.js'

  // `ondelete()` returns `{ ok: true }` or `{ ok: false, status, code, message }`. When it also returns
  // `undo` (an async function that restores the page, given to space admins only), the toast has an Undo
  // button for 10 s. A `ticket` ({ key, subtasks }) words the question for a ticket.
  let {
    open = $bindable(false),
    page,
    pages = [],
    ticket = undefined,
    ondelete,
  } = $props()

  let alert = $state(undefined)
  let busy = $state(false)
  let wasOpen = false
  const UNDO_MS = 10000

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

  function toastMoved(title, undo) {
    const id = pushToast({
      message: t.moved(title),
      duration: undo ? UNDO_MS : undefined,
      action: undo
        ? {
            label: t.undo,
            onclick: async () => {
              dismissToast(id)
              const back = await undo()
              pushToast({ message: back.ok ? t.undone(title) : t.undoFail })
            },
          }
        : undefined,
    })
  }

  async function confirm() {
    if (busy) return
    alert = undefined
    busy = true
    const res = await ondelete()
    busy = false
    if (res.ok) {
      open = false
      if (page?.title) toastMoved(page.title, res.undo)
      return
    }
    alert = {
      title: ticket ? t.ticketFailTitle : t.failTitle,
      message: res.code === 'invalid' && res.message ? res.message : t.fail,
    }
  }
</script>

<Dialog bind:open title={t.title} closeLabel={t.close}>
  {#if alert}<FormAlert title={alert.title} message={alert.message} />{/if}
  <p class="message">{ticket ? t.ticketMessage(ticket.key, page?.title ?? '', ticket.subtasks) : t.message(page?.title ?? '', childCount)}</p>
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
