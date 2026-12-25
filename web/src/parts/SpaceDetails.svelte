<script>
  import Button from '../ui/Button.svelte'
  import Input from '../ui/Input.svelte'
  import ReadonlyField from '../ui/ReadonlyField.svelte'
  import Textarea from '../ui/Textarea.svelte'
  import { details as t } from '../app/strings/settings.js'

  // canEdit is true for space admins only. Everyone else sees the same facts as plain text.
  // onsave(name, description) resolves to an api result.
  let { space, canEdit, onsave } = $props()

  // The screen re-creates this part when the saved values change, so reading the initial value is intended.
  // svelte-ignore state_referenced_locally
  let name = $state(space.name)
  // svelte-ignore state_referenced_locally
  let description = $state(space.description)
  let nameError = $state(undefined)
  let descriptionError = $state(undefined)
  let alert = $state(undefined)
  let saving = $state(false)
  // Only needed after a failed save, so it stays out of the first load (FRONTEND rule 11).
  let FormAlert = $state(null)

  async function submit(event) {
    event.preventDefault()
    if (saving) return
    alert = undefined
    nameError = !name.trim() ? t.nameMissing : name.trim().length > 80 ? t.nameLong : undefined
    descriptionError = description.trim().length > 500 ? t.descriptionLong : undefined
    if (nameError || descriptionError) return
    saving = true
    const res = await onsave(name, description)
    saving = false
    if (res.ok) return
    FormAlert ??= (await import('../ui/FormAlert.svelte')).default
    alert = { title: t.failTitle, message: res.code === 'invalid' ? res.message : t.fail }
  }
</script>

{#if canEdit}
  <form class="form" onsubmit={submit} novalidate>
    {#if alert && FormAlert}<FormAlert title={alert.title} message={alert.message} />{/if}
    <Input label={t.name} bind:value={name} error={nameError} required />
    <Textarea label={t.description} hint={t.descriptionHint} bind:value={description} error={descriptionError} rows={4} />
    <ReadonlyField label={t.key} value={space.key} hint={t.keyHint} mono />
    <div class="actions">
      <Button type="submit" variant="primary" loading={saving}>{saving ? t.busy : t.save}</Button>
    </div>
  </form>
{:else}
  <div class="form">
    <p class="note">{t.readonly}</p>
    <ReadonlyField label={t.name} value={space.name} />
    <ReadonlyField label={t.description} value={space.description || t.none} />
    <ReadonlyField label={t.key} value={space.key} mono />
  </div>
{/if}

<style>
  .form {
    display: flex;
    flex-direction: column;
    gap: var(--field-gap);
    max-width: var(--content-max);
  }

  .note {
    margin: 0;
    font-size: var(--t-small);
    color: var(--ink-muted);
  }

  .actions {
    display: flex;
  }
</style>
