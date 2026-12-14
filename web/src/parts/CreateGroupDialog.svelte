<script>
  import { tick } from 'svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Input from '../ui/Input.svelte'
  import Textarea from '../ui/Textarea.svelte'
  import Button from '../ui/Button.svelte'
  import FormAlert from '../ui/FormAlert.svelte'
  import { createGroup as t } from '../app/strings/groups.js'

  // `oncreate(name, description)` returns `{ ok: true, data }` or `{ ok: false, status, message }`.
  let { open = $bindable(false), oncreate } = $props()

  let name = $state('')
  let description = $state('')
  let nameError = $state(undefined)
  let descriptionError = $state(undefined)
  let alert = $state(undefined)
  let busy = $state(false)
  let formEl = $state(null)

  $effect(() => {
    if (!open) {
      name = ''
      description = ''
      nameError = undefined
      descriptionError = undefined
      alert = undefined
      busy = false
    }
  })

  async function focusInvalid() {
    await tick()
    formEl?.querySelector('[aria-invalid="true"]')?.focus()
  }

  async function submit(event) {
    event.preventDefault()
    if (busy) return
    alert = undefined
    const n = name.trim()
    const d = description.trim()
    nameError = !n ? t.nameMissing : n.length > 80 ? t.nameLong : undefined
    descriptionError = d.length > 500 ? t.descriptionLong : undefined
    if (nameError || descriptionError) {
      await focusInvalid()
      return
    }
    busy = true
    const res = await oncreate(n, d)
    busy = false
    if (res.ok) {
      open = false
      return
    }
    if (res.status === 422) {
      if (/\bdescription\b/i.test(res.message)) {
        descriptionError = res.message
      } else {
        nameError = res.message
      }
      await focusInvalid()
    } else {
      alert = { title: t.failTitle, message: t.fail }
    }
  }
</script>

<Dialog bind:open title={t.title} closeLabel={t.close}>
  <form class="form" bind:this={formEl} onsubmit={submit} novalidate>
    {#if alert}<FormAlert title={alert.title} message={alert.message} />{/if}
    <Input
      label={t.name}
      name="name"
      autocomplete="off"
      bind:value={name}
      error={nameError}
    />
    <Textarea
      label={t.description}
      name="description"
      hint={t.descriptionHint}
      bind:value={description}
      error={descriptionError}
      rows={3}
    />
    <div class="actions">
      <Button variant="ghost" onclick={() => (open = false)}>{t.cancel}</Button>
      <Button type="submit" variant="primary" loading={busy}>{busy ? t.busy : t.submit}</Button>
    </div>
  </form>
</Dialog>

<style>
  .form {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    gap: var(--s-2);
  }
</style>
