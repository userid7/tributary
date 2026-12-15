<script>
  import Dialog from '../ui/Dialog.svelte'
  import Button from '../ui/Button.svelte'
  import Input from '../ui/Input.svelte'
  import FormAlert from '../ui/FormAlert.svelte'
  import { pushToast } from '../ui/toast.svelte.js'
  import { deleteSpaceDialog as t } from '../app/strings/spaceTrash.js'

  let {
    open = $bindable(false),
    space,
    ondelete,
    ondeleted = undefined,
  } = $props()

  let typed = $state('')
  let alert = $state(undefined)
  let busy = $state(false)
  let wasOpen = false

  let blocked = $derived(!space?.key || typed !== space.key)

  $effect(() => {
    if (open && !wasOpen) {
      wasOpen = true
      typed = ''
      alert = undefined
      busy = false
    } else if (!open && wasOpen) {
      wasOpen = false
    }
  })

  async function confirm() {
    if (busy || blocked) return
    alert = undefined
    busy = true
    const res = await ondelete()
    busy = false
    if (res.ok) {
      open = false
      if (space?.name) pushToast({ message: t.deletedToast(space.name) })
      ondeleted?.()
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
  <p class="message">{t.message(space?.name ?? '', space?.key ?? '')}</p>
  <Input
    label={t.typeLabel(space?.key ?? '')}
    name="confirm-space-key"
    autocomplete="off"
    bind:value={typed}
  />
  {#snippet footer()}
    <Button variant="secondary" disabled={busy} onclick={() => (open = false)}>{t.cancel}</Button>
    <Button variant="destructive" disabled={blocked} loading={busy} onclick={confirm}>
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
