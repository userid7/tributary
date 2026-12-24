<script>
  import AuthLayout from '../parts/AuthLayout.svelte'
  import Header from '../parts/Header.svelte'
  import NewPasswordFields from '../parts/NewPasswordFields.svelte'
  import FormAlert from '../ui/FormAlert.svelte'
  import Button from '../ui/Button.svelte'
  import { logOut } from '../app/session.svelte.js'
  import { changePassword } from '../app/account.js'
  import { theme, toggleTheme } from '../app/theme.svelte.js'
  import { checkNewPassword } from '../app/password.js'
  import { choose as t } from '../app/strings/account.js'
  import { bar } from '../app/strings/bar.js'

  let password = $state('')
  let confirm = $state('')
  let errors = $state({})
  let alert = $state(undefined)
  let busy = $state(false)
  let form = $state(undefined)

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
    const res = await changePassword(undefined, password)
    busy = false
    if (!res.ok) alert = { title: t.failedTitle, message: t.failed }
  }
</script>

<Header
  onlogout={logOut}
  logoutLabel={bar.logout}
  ontheme={toggleTheme}
  themeLabel={theme.current === 'dark' ? bar.toLight : bar.toDark}
/>
<main>
  <AuthLayout title={t.heading} bar>
    <form class="form" bind:this={form} onsubmit={submit} novalidate>
      <p class="intro">{t.intro}</p>
      {#if alert}<FormAlert title={alert.title} message={alert.message} />{/if}
      <NewPasswordFields
        large
        bind:password
        bind:confirm
        passwordError={errors.password}
        confirmError={errors.confirm}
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

  .intro {
    margin: 0;
  }
</style>
