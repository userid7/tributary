<script>
  import { onMount, tick } from 'svelte'
  import Header from '../parts/Header.svelte'
  import NewPasswordFields from '../parts/NewPasswordFields.svelte'
  import FormAlert from '../ui/FormAlert.svelte'
  import Input from '../ui/Input.svelte'
  import ReadonlyField from '../ui/ReadonlyField.svelte'
  import Button from '../ui/Button.svelte'
  import { pushToast } from '../ui/toast.svelte.js'
  import { session } from '../app/session.svelte.js'
  import { saveProfile, changePassword } from '../app/account.js'
  import { checkNewPassword } from '../app/password.js'
  import { profile as t } from '../app/strings/account.js'

  let displayName = $state(session.user?.display_name ?? '')
  let email = $state(session.user?.email ?? '')
  let nameError = $state(undefined)
  let emailError = $state(undefined)
  let profileAlert = $state(undefined)
  let saving = $state(false)

  let current = $state('')
  let next = $state('')
  let confirm = $state('')
  let currentError = $state(undefined)
  let errors = $state({})
  let passwordAlert = $state(undefined)
  let changing = $state(false)

  // The API keys section loads on demand, so Profile's first load stays small (FRONTEND rule 11).
  let ApiKeys = $state(null)
  onMount(() => {
    import('../parts/ApiKeys.svelte').then((m) => (ApiKeys = m.default))
  })

  const timeOf = (until) =>
    new Date(until * 1000).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })

  async function submitProfile(event) {
    event.preventDefault()
    if (saving) return
    profileAlert = undefined
    emailError = undefined
    nameError = displayName.trim() ? undefined : t.displayNameMissing
    if (nameError) return
    saving = true
    const form = event.target
    const res = await saveProfile(displayName, email)
    saving = false
    if (res.ok) {
      displayName = res.data.user.display_name
      email = res.data.user.email ?? ''
      pushToast({ message: t.saved })
    } else if (res.code === 'invalid' && /email/i.test(res.message)) {
      emailError = t.emailInvalid
      await tick()
      form.querySelector('[name="email"]').focus()
    } else if (res.code === 'invalid') {
      profileAlert = { title: t.saveFailedTitle, message: res.message }
    } else {
      profileAlert = { title: t.saveFailedTitle, message: t.saveFailed }
    }
  }

  async function submitPassword(event) {
    event.preventDefault()
    if (changing) return
    passwordAlert = undefined
    currentError = current ? undefined : t.currentMissing
    errors = checkNewPassword(next, confirm)
    if (currentError || errors.password || errors.confirm) return
    changing = true
    const res = await changePassword(current, next)
    changing = false
    if (res.ok) {
      current = next = confirm = ''
      pushToast({ message: t.changed })
    } else if (res.code === 'wrong_password') {
      currentError = t.wrongCurrent
      current = ''
    } else if (res.code === 'locked') {
      passwordAlert = { title: t.lockedTitle, message: t.locked(timeOf(res.until)) }
    } else if (res.code === 'invalid') {
      errors = { password: res.message }
    } else {
      passwordAlert = { title: t.changeFailedTitle, message: t.changeFailed }
    }
  }
</script>

<Header profileHref="/profile" />
<main class="main">
  <h1>{t.heading}</h1>
  <nav aria-label="Your account"><a class="nav-link" href="/profile/notifications">{t.notificationsLink}</a></nav>

  <form class="form" onsubmit={submitProfile} novalidate>
    {#if profileAlert}<FormAlert title={profileAlert.title} message={profileAlert.message} />{/if}
    <ReadonlyField label={t.username} value={session.user?.username} hint={t.usernameHint} mono />
    <Input label={t.displayName} name="display-name" autocomplete="name" bind:value={displayName} error={nameError} />
    <Input
      label={t.email}
      name="email"
      type="email"
      autocomplete="email"
      placeholder={t.emailPlaceholder}
      bind:value={email}
      error={emailError}
    />
    <div><Button type="submit" variant="primary" loading={saving}>{saving ? t.saving : t.save}</Button></div>
  </form>

  {#if session.noLogin}
    <p class="note">{t.noLogin}</p>
  {:else}
  <h2 class="subheading">{t.passwordHeading}</h2>
  <form class="form" onsubmit={submitPassword} novalidate>
    {#if passwordAlert}<FormAlert title={passwordAlert.title} message={passwordAlert.message} />{/if}
    <Input
      label={t.current}
      name="current-password"
      type="password"
      autocomplete="current-password"
      bind:value={current}
      error={currentError}
    />
    <NewPasswordFields
      bind:password={next}
      bind:confirm
      passwordError={errors.password}
      confirmError={errors.confirm}
    />
    <p class="note">{t.sessionsNote}</p>
    <div><Button type="submit" loading={changing}>{changing ? t.changing : t.change}</Button></div>
  </form>
  {/if}

  {#if ApiKeys}<ApiKeys />{/if}
</main>

<style>
  .main {
    padding: var(--page-top) var(--page-x);
    max-width: var(--content-max);
    display: flex;
    flex-direction: column;
    gap: var(--block-gap);
  }

  .subheading {
    margin: 0;
    font-size: var(--t-h3);
    line-height: var(--t-h3-lh);
    font-weight: 600;
  }

  .subheading {
    margin-top: calc(var(--section-gap) - var(--block-gap));
    margin-bottom: calc(var(--head-gap) - var(--block-gap));
  }

  .main > :global(.panel) {
    margin-top: calc(var(--section-gap) - var(--block-gap));
  }

  .nav-link {
    position: relative;
    color: var(--action);
  }

  /* 44 px tap area without moving anything. */
  @media (pointer: coarse) {
    .nav-link::after {
      content: '';
      position: absolute;
      top: 50%;
      left: 0;
      width: 100%;
      height: var(--touch-target);
      transform: translateY(-50%);
    }
  }

  .form {
    max-width: var(--auth-w);
    display: flex;
    flex-direction: column;
    gap: var(--field-gap);
  }

  .note {
    margin: 0;
  }
</style>
