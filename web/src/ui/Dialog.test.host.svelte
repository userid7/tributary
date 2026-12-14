<script>
  import Dialog from './Dialog.svelte'
  import Input from './Input.svelte'
  import Button from './Button.svelte'

  let open = $state(false)
  let title = $state('')
</script>

<Button onclick={() => (open = true)}>Open dialog</Button>

<Dialog bind:open title="Create page">
  <Input label="Page title" bind:value={title} />
  {#snippet footer()}
    <Button variant="primary" onclick={() => (open = false)}>Create</Button>
  {/snippet}
</Dialog>
