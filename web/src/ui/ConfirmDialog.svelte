<script>
  import Dialog from './Dialog.svelte'
  import Button from './Button.svelte'
  import Input from './Input.svelte'

  let {
    open = $bindable(false),
    title,
    message,
    confirmLabel,
    cancelLabel = 'Cancel',
    typeToConfirm = undefined,
    typeLabel = typeToConfirm ? `Type ${typeToConfirm} to confirm` : '',
    onConfirm,
  } = $props()

  let typed = $state('')
  let blocked = $derived(typeToConfirm !== undefined && typed !== typeToConfirm)

  $effect(() => {
    if (!open) typed = ''
  })

  function confirm() {
    open = false
    onConfirm?.()
  }
</script>

<Dialog bind:open {title}>
  <p class="message">{message}</p>
  {#if typeToConfirm !== undefined}
    <Input label={typeLabel} bind:value={typed} autocomplete="off" />
  {/if}
  {#snippet footer()}
    <Button onclick={() => (open = false)}>{cancelLabel}</Button>
    <Button variant="destructive" disabled={blocked} onclick={confirm}>{confirmLabel}</Button>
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
