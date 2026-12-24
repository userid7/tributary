<script>
  import AuthLayout from '../parts/AuthLayout.svelte'
  import NewPasswordFields from '../parts/NewPasswordFields.svelte'
  import ErrorState from '../ui/ErrorState.svelte'
  import FormAlert from '../ui/FormAlert.svelte'
  import Loading from '../ui/Loading.svelte'
  import Button from '../ui/Button.svelte'
  import { api } from '../app/api.js'
  import { go } from '../app/router.svelte.js'
  import { loadSession } from '../app/session.svelte.js'
  import { checkNewPassword } from '../app/password.js'
  import { welcome as t } from '../app/strings/signin.js'

  // A one-time sign-in link (SPEC 13): public, no session. The page only learns the person's name;
  // an unknown, used, expired or deactivated link all look the same.
  let { params } = $props()

  const url = $derived(`/api/welcome/${encodeURIComponent(params.token)}`)

  let status = $state('checking') // checking | ready | invalid | error
  let name = $state('')
  let username = $state('')
  let password = $state('')
  let confirm = $state('')
  let errors = $state({})
  let alert = $state(undefined)
  let busy = $state(false)
  let form = $state(undefined)

  async function check() {
    status = 'checking'
    const res = await api.get(url)
    if (res.ok) {
      name = res.data.display_name
      username = res.data.username
      status = 'ready'
    } else {
      status = res.status === 404 ? 'invalid' : 'error'
    }
  }

  $effect(() => {
    check()
  })

  // The first password field, so the person can start typing at once.
  $effect(() => form?.querySelector('input')?.focus())

  async function submit(event) {
    event.preventDefault()
    if (busy) return
    alert = undefined
    errors = checkNewPassword(password, confirm)
    if (errors.password || errors.confirm) {
      form.querySelector('[aria-invalid="true"]')?.focus()
      return
    }
    busy = true
    const res = await api.post(url, { new_password: password })
    if (res.ok) {
      await loadSession()
      go('/', { replace: true })
      return
    }
    busy = false
    if (res.status === 404) status = 'invalid'
    else alert = { title: t.failedTitle, message: res.status === 422 ? res.message : t.failed }
  }
</script>

<main>
  {#if status === 'ready'}
    <AuthLayout title={t.heading(name)}>
      <form class="form" bind:this={form} onsubmit={submit} novalidate>
        <p class="intro">{t.username(username)}</p>
        <p class="intro">{t.intro}</p>
        {#if alert}<FormAlert title={alert.title} message={alert.message} />{/if}
        <NewPasswordFields large bind:password bind:confirm passwordError={errors.password} confirmError={errors.confirm} />
        <Button type="submit" variant="primary" size="large" block loading={busy}>
          {busy ? t.busy : t.submit}
        </Button>
      </form>
    </AuthLayout>
  {:else if status === 'invalid'}
    <AuthLayout title={t.invalidHeading}>
      <p class="intro">{t.invalid}</p>
      <Button variant="secondary" size="large" block href="/login">{t.toLogin}</Button>
    </AuthLayout>
  {:else if status === 'error'}
    <AuthLayout title={t.errorTitle}>
      <ErrorState cause={t.error} action={{ label: t.retry, onclick: check }} />
    </AuthLayout>
  {:else}
    <AuthLayout title={t.welcomeShort}>
      <Loading variant="rows" label={t.checking} />
    </AuthLayout>
  {/if}
</main>

<style>
  .form {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
  }

  .intro {
    margin: 0;
  }
</style>
