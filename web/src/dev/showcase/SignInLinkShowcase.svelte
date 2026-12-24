<script>
  import AuthLayout from '../../parts/AuthLayout.svelte'
  import NewPasswordFields from '../../parts/NewPasswordFields.svelte'
  import SecretDialog from '../../parts/SecretDialog.svelte'
  import SecretReveal from '../../parts/SecretReveal.svelte'
  import Button from '../../ui/Button.svelte'
  import ErrorState from '../../ui/ErrorState.svelte'
  import FormAlert from '../../ui/FormAlert.svelte'
  import Loading from '../../ui/Loading.svelte'
  import { welcome as w, createLink as l } from '../../app/strings/signin.js'

  // The Welcome screen needs a server, so its states are composed here from the same parts and strings.
  let linkOpen = $state(false)
  let passwordOpen = $state(false)
  const person = { display_name: 'Dana Whitfield', username: 'dana' }
</script>

<section class="panel">
  <h2>Sign-in links (DESIGN 5.11, 5.14, 5.16)</h2>
  <p class="note">
    The Welcome screen (public, from a one-time link), the link reveal that Create user and User detail share with the temporary password,
    and the choice in Create user (shown in the Site admin section above).
  </p>

  <h3>Welcome screen: ready, saving failed, expired or used, link could not be checked, checking</h3>
  <div class="row">
    <div class="frame">
      <AuthLayout title={w.heading('Dana Whitfield')}>
        <form class="form" onsubmit={(e) => e.preventDefault()}>
          <p class="intro">{w.intro}</p>
          <NewPasswordFields large />
          <Button type="submit" variant="primary" size="large" block>{w.submit}</Button>
        </form>
      </AuthLayout>
    </div>
    <div class="frame">
      <AuthLayout title={w.heading('Dana Whitfield')}>
        <form class="form" onsubmit={(e) => e.preventDefault()}>
          <p class="intro">{w.intro}</p>
          <FormAlert title={w.failedTitle} message={w.failed} />
          <NewPasswordFields large password="a long enough password" confirm="a long enough password" />
          <Button type="submit" variant="primary" size="large" block loading>{w.busy}</Button>
        </form>
      </AuthLayout>
    </div>
    <div class="frame">
      <AuthLayout title={w.invalidHeading}>
        <p class="intro">{w.invalid}</p>
        <Button variant="secondary" size="large" block href="/login">{w.toLogin}</Button>
      </AuthLayout>
    </div>
    <div class="frame">
      <AuthLayout title={w.errorTitle}>
        <ErrorState cause={w.error} action={{ label: w.retry, onclick: () => {} }} />
      </AuthLayout>
    </div>
    <div class="frame">
      <AuthLayout title={w.welcomeShort}>
        <Loading variant="rows" label={w.checking} delay={0} />
      </AuthLayout>
    </div>
  </div>

  <h3>Link reveal in the Create user result (SecretReveal)</h3>
  <SecretReveal
    label={l.label}
    value="https://wiki.example.com/welcome/3f9c1a7e5b2d48a6c0e1f7a9b4d6c8e2a1f3b5d7c9e0a2b4d6f8a1c3e5b7d9f1"
    copyLabel={l.copy}
    copiedLabel={l.copied}
    notice={l.notice}
  />

  <h3>User detail reveal dialogs: Make a sign-in link, and Reset password</h3>
  <div class="buttons">
    <Button onclick={() => (linkOpen = true)}>Open the link dialog</Button>
    <Button onclick={() => (passwordOpen = true)}>Open the temporary password dialog</Button>
  </div>
  <SecretDialog bind:open={linkOpen} kind="link" {person} value="https://wiki.example.com/welcome/sample" />
  <SecretDialog bind:open={passwordOpen} kind="password" {person} value="sample-temp-password-value" />
</section>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
    padding: var(--s-4);
    background: var(--chrome);
    border: 1px solid var(--line);
    border-radius: var(--r-2);
  }

  h2 {
    margin: 0;
    font-size: var(--t-h2);
    line-height: var(--t-h2-lh);
    letter-spacing: var(--t-h2-ls);
    font-weight: 600;
  }

  h3 {
    margin: var(--s-3) 0 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    font-weight: 600;
    color: var(--ink-muted);
  }

  .note {
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
  }

  .row {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(300px, 1fr));
    gap: var(--s-4);
  }

  .frame {
    padding: var(--s-4);
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--r-2);
  }

  .frame :global(.page) {
    padding-top: var(--s-4);
  }

  .form {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
  }

  .intro {
    margin: 0;
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-2);
  }
</style>
