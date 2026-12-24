<script>
  import AuthLayout from '../parts/AuthLayout.svelte'
  import FormAlert from '../ui/FormAlert.svelte'
  import Input from '../ui/Input.svelte'
  import Button from '../ui/Button.svelte'
  import { go } from '../app/router.svelte.js'
  import { session, logIn, safeNext } from '../app/session.svelte.js'
  import { login as t } from '../app/strings/login.js'

  let username = $state('')
  let password = $state('')
  let usernameError = $state(undefined)
  let passwordError = $state(undefined)
  let alert = $state(undefined)
  let busy = $state(false)
  let form = $state(undefined)

  function timeOf(until) {
    return new Date(until * 1000).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })
  }

  function alertFor(res) {
    if (res.code === 'locked') return { title: t.lockedTitle, message: t.locked(timeOf(res.until)) }
    if (res.code === 'deactivated') return { title: t.deactivatedTitle, message: t.deactivated }
    if (res.code === 'bad_credentials') return { title: t.badCredentialsTitle, message: t.badCredentials }
    return { title: t.networkTitle, message: t.network }
  }

  // Typing your username right away works: focus starts on the first field.
  $effect(() => form?.querySelector('input')?.focus())

  // Also covers opening /login while already logged in.
  $effect(() => {
    if (session.status === 'in') {
      go(safeNext(new URLSearchParams(location.search).get('next')), { replace: true })
    }
  })

  async function submit(event) {
    event.preventDefault()
    if (busy) return
    alert = undefined
    usernameError = username.trim() ? undefined : t.usernameMissing
    passwordError = password ? undefined : t.passwordMissing
    if (usernameError || passwordError) {
      form.querySelector('[aria-invalid="true"]')?.focus()
      return
    }
    busy = true
    const res = await logIn(username, password)
    busy = false
    if (!res.ok) {
      alert = alertFor(res)
      password = ''
    }
  }
</script>

<main>
<AuthLayout title={t.heading} tagline={t.tagline} help={t.help}>
  <form class="form" bind:this={form} onsubmit={submit} novalidate>
    {#if alert}<FormAlert title={alert.title} message={alert.message} />{/if}
    <Input
      large
      label={t.username}
      name="username"
      autocomplete="username"
      bind:value={username}
      error={usernameError}
    />
    <Input
      large
      label={t.password}
      name="password"
      type="password"
      autocomplete="current-password"
      bind:value={password}
      error={passwordError}
    />
    <Button type="submit" variant="primary" size="large" block loading={busy}>
      {busy ? t.busy : t.submit}
    </Button>
  </form>
</AuthLayout>
</main>

<style>
  .form {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
  }
</style>
