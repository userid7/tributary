<script>
  import { tick } from 'svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Input from '../ui/Input.svelte'
  import Switch from '../ui/Switch.svelte'
  import Button from '../ui/Button.svelte'
  import FormAlert from '../ui/FormAlert.svelte'
  import SecretReveal from './SecretReveal.svelte'
  import { createUser as t } from '../app/strings/admin.js'

  // `oncreate(username, displayName, isSiteAdmin)` returns `{ ok: true, data }` or `{ ok: false, status, message }`.
  let { open = $bindable(false), oncreate } = $props()

  let username = $state('')
  let displayName = $state('')
  let isSiteAdmin = $state(false)
  let usernameError = $state(undefined)
  let displayNameError = $state(undefined)
  let alert = $state(undefined)
  let busy = $state(false)
  let created = $state(null)
  let formEl = $state(null)

  $effect(() => {
    if (!open) {
      created = null
      username = ''
      displayName = ''
      isSiteAdmin = false
      usernameError = undefined
      displayNameError = undefined
      alert = undefined
      busy = false
    }
  })

  function checkUsername(u) {
    if (u.length < 2 || u.length > 32) return t.usernameLength
    if (!/^[a-z0-9-]+$/.test(u)) return t.usernameChars
    return undefined
  }

  async function focusInvalid() {
    await tick()
    formEl?.querySelector('[aria-invalid="true"]')?.focus()
  }

  async function submit(event) {
    event.preventDefault()
    if (busy || created) return
    alert = undefined
    const name = displayName.trim()
    usernameError = checkUsername(username)
    displayNameError = !name ? t.displayNameMissing : name.length > 80 ? t.displayNameLong : undefined
    if (usernameError || displayNameError) {
      await focusInvalid()
      return
    }
    busy = true
    const res = await oncreate(username, name, isSiteAdmin)
    busy = false
    if (res.ok) {
      created = res.data
      return
    }
    if (res.status === 422) {
      if (/\busername\b/i.test(res.message)) {
        usernameError = res.message
      } else if (/\bdisplay name\b/i.test(res.message)) {
        displayNameError = res.message
      } else {
        alert = { title: t.failTitle, message: res.message }
      }
      await focusInvalid()
    } else {
      alert = { title: t.failTitle, message: t.fail }
    }
  }

  function close() {
    open = false
  }
</script>

<Dialog bind:open title={t.title} closeLabel={t.close}>
  {#if created}
    <p class="summary">{t.createdSummary(created.user.display_name, created.user.username)}</p>
    <SecretReveal
      label={t.tempPasswordLabel}
      value={created.temporary_password}
      copyLabel={t.copyPassword}
      copiedLabel={t.copiedPassword}
      notice={t.tempPasswordNotice}
    />
    <div class="actions">
      <Button variant="primary" onclick={close}>{t.done}</Button>
    </div>
  {:else}
    <form class="form" bind:this={formEl} onsubmit={submit} novalidate>
      {#if alert}<FormAlert title={alert.title} message={alert.message} />{/if}
      <Input
        label={t.username}
        name="username"
        autocomplete="off"
        hint={t.usernameHint}
        bind:value={username}
        error={usernameError}
      />
      <Input
        label={t.displayName}
        name="display_name"
        autocomplete="off"
        bind:value={displayName}
        error={displayNameError}
      />
      <Switch label={t.siteAdmin} bind:checked={isSiteAdmin} />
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

  .summary {
    margin: 0;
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
