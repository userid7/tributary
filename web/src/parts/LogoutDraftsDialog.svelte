<script>
  import Dialog from '../ui/Dialog.svelte'
  import Button from '../ui/Button.svelte'
  import { logoutDrafts as t } from '../app/strings/logoutDrafts.js'

  // Mounted by app/logout.js. `onlogout(remove)` is a choice to log out (remove: delete the drafts first); Escape,
  // Close and Cancel keep the person signed in. `onclose` follows every way out, so the caller can unmount.
  let { count, onlogout, onclose } = $props()

  let open = $state(true)

  $effect(() => {
    if (!open) onclose()
  })

  function logOut(remove) {
    onlogout(remove)
    open = false
  }
</script>

<Dialog bind:open title={t.title} closeLabel={t.close}>
  <p class="message">{t.message(count)}</p>
  <p class="hint">{t.hint}</p>
  {#snippet footer()}
    <Button onclick={() => (open = false)}>{t.cancel}</Button>
    <Button onclick={() => logOut(false)}>{t.keepAndLogOut}</Button>
    <Button variant="primary" onclick={() => logOut(true)}>{t.deleteAndLogOut}</Button>
  {/snippet}
</Dialog>

<style>
  .message,
  .hint {
    margin: 0;
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
  }

  .message {
    color: var(--ink);
  }

  .hint {
    color: var(--ink-muted);
  }
</style>
