<script>
  import Button from '../ui/Button.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import FormAlert from '../ui/FormAlert.svelte'
  import { restore as t } from '../app/strings/history.js'

  // `onrestore` resolves to the api result; the parent handles success (toast, navigation).
  let { version, onrestore } = $props()

  let open = $state(false)
  let busy = $state(false)
  let failed = $state(false)

  function show() {
    failed = false
    open = true
  }

  async function confirm() {
    busy = true
    failed = false
    const res = await onrestore(version)
    busy = false
    if (res.ok) open = false
    else failed = true
  }
</script>

<Button onclick={show}>{t.action(version)}</Button>

<Dialog bind:open title={t.title(version)}>
  <p class="message">{t.message(version)}</p>
  {#if failed}
    <FormAlert title={t.failTitle} message={t.fail} />
  {/if}
  {#snippet footer()}
    <Button onclick={() => (open = false)}>{t.cancel}</Button>
    <Button variant="primary" disabled={busy} onclick={confirm}>{busy ? t.busy : t.confirm(version)}</Button>
  {/snippet}
</Dialog>

<style>
  .message {
    margin: 0 0 var(--s-3);
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
  }
</style>
