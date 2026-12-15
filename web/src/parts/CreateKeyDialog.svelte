<script>
  import Dialog from '../ui/Dialog.svelte'
  import Input from '../ui/Input.svelte'
  import Button from '../ui/Button.svelte'
  import FormAlert from '../ui/FormAlert.svelte'
  import SecretReveal from './SecretReveal.svelte'
  import { createKey as t } from '../app/strings/apikeys.js'

  // `oncreate(name)` returns `{ ok: true, data: { token, secret } }` or `{ ok: false, status, message }`.
  // `ondone` runs when the dialog closes after a key was made, so the list can refresh.
  let { open = $bindable(false), person = 'You', oncreate, ondone = undefined } = $props()

  let name = $state('')
  let nameError = $state(undefined)
  let alert = $state(undefined)
  let busy = $state(false)
  let created = $state(null)

  $effect(() => {
    if (!open) {
      created = null
      name = ''
      nameError = undefined
      alert = undefined
      busy = false
    }
  })

  async function submit(event) {
    event.preventDefault()
    if (busy || created) return
    alert = undefined
    const trimmed = name.trim()
    nameError = !trimmed ? t.nameMissing : trimmed.length > 60 ? t.nameLong : undefined
    if (nameError) return
    busy = true
    const res = await oncreate(trimmed)
    busy = false
    if (res.ok) {
      created = res.data
    } else if (res.status === 422) {
      nameError = res.message
    } else {
      alert = { title: t.failTitle, message: t.fail }
    }
  }

  function close() {
    const made = created !== null
    open = false
    if (made) ondone?.()
  }
</script>

<Dialog bind:open title={t.title} closeLabel={t.close} onclose={() => created && ondone?.()}>
  {#if created}
    <SecretReveal
      label={t.secretLabel}
      value={created.secret}
      copyLabel={t.copy}
      copiedLabel={t.copied}
      notice={t.notice}
    />
    <p class="note">{t.shownAs(person, created.token.name)}</p>
    <div class="actions"><Button variant="primary" onclick={close}>{t.done}</Button></div>
  {:else}
    <form class="form" onsubmit={submit} novalidate>
      {#if alert}<FormAlert title={alert.title} message={alert.message} />{/if}
      <Input
        label={t.name}
        name="key-name"
        autocomplete="off"
        placeholder={t.namePlaceholder}
        hint={t.hint(person)}
        bind:value={name}
        error={nameError}
      />
      <div class="actions">
        <Button variant="ghost" onclick={close}>{t.cancel}</Button>
        <Button type="submit" variant="primary" loading={busy}>{busy ? t.busy : t.submit}</Button>
      </div>
    </form>
  {/if}
</Dialog>

<style>
  .form {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
  }

  .note {
    margin: var(--s-3) 0;
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
    color: var(--ink);
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    gap: var(--s-2);
  }
</style>
