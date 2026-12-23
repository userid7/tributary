<script>
  import Dialog from '../ui/Dialog.svelte'
  import Input from '../ui/Input.svelte'
  import Button from '../ui/Button.svelte'
  import FormAlert from '../ui/FormAlert.svelte'
  import { create as t } from '../app/strings/spaceCreate.js'

  // `oncreate(key, name)` answers the API result: { ok: true } or { ok: false, status, message }.
  let { open = $bindable(false), oncreate } = $props()

  let name = $state('')
  let key = $state('')
  let keyTouched = $state(false)
  let nameError = $state(undefined)
  let keyError = $state(undefined)
  let alert = $state(undefined)
  let busy = $state(false)

  const slug = (s) =>
    s
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, '-')
      .replace(/^-+|-+$/g, '')
      .slice(0, 32)

  // The key follows the name until the person edits the key themselves.
  function nameInput() {
    if (!keyTouched) key = slug(name)
  }

  function checkKey(k) {
    if (k.length < 2 || k.length > 32) return t.keyLength
    if (!/^[a-z0-9-]+$/.test(k)) return t.keyChars
    return undefined
  }

  async function submit(event) {
    event.preventDefault()
    if (busy) return
    alert = undefined
    const n = name.trim()
    nameError = !n ? t.nameMissing : n.length > 80 ? t.nameLong : undefined
    keyError = checkKey(key)
    if (nameError || keyError) return
    busy = true
    const res = await oncreate(key, n)
    busy = false
    if (res.ok) return
    if (res.status === 422) {
      if (/\bkey\b/i.test(res.message)) keyError = res.message
      else nameError = res.message
    } else {
      alert = { title: t.failTitle, message: t.fail }
    }
  }
</script>

<Dialog bind:open title={t.title} closeLabel={t.close}>
  <form class="form" onsubmit={submit} novalidate>
    {#if alert}<FormAlert title={alert.title} message={alert.message} />{/if}
    <Input label={t.name} name="name" autocomplete="off" bind:value={name} oninput={nameInput} error={nameError} />
    <Input
      label={t.key}
      name="key"
      autocomplete="off"
      hint={t.keyHint}
      bind:value={key}
      oninput={() => (keyTouched = true)}
      error={keyError}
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
