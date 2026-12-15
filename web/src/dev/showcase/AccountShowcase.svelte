<script>
  import Header from '../../parts/Header.svelte'
  import NewPasswordFields from '../../parts/NewPasswordFields.svelte'
  import { fields } from '../../app/strings/account.js'
  import { bar } from '../../app/strings/bar.js'
  import { checkNewPassword } from '../../app/password.js'

  let empty = $state({ password: '', confirm: '' })
  let short = $state({ password: 'short', confirm: 'short' })
  let mismatch = $state({ password: 'twelve chars ok', confirm: 'twelve chars no' })
  const shortErrors = checkNewPassword(short.password, short.confirm)
  const mismatchErrors = checkNewPassword(mismatch.password, mismatch.confirm)
  const noop = () => {}
</script>

<section class="panel">
  <h2>NewPasswordFields</h2>
  <p class="note">The new password entered twice: empty, too short, and not matching.</p>
  <div class="grid">
    <div class="stack"><NewPasswordFields bind:password={empty.password} bind:confirm={empty.confirm} /></div>
    <div class="stack">
      <NewPasswordFields bind:password={short.password} bind:confirm={short.confirm} passwordError={shortErrors.password} />
    </div>
    <div class="stack">
      <NewPasswordFields
        bind:password={mismatch.password}
        bind:confirm={mismatch.confirm}
        confirmError={mismatchErrors.confirm}
      />
    </div>
  </div>
</section>

<section class="panel">
  <h2>Header (account)</h2>
  <p class="note">Minimal bar for Choose a new password, and the full bar with the name linking to Profile.</p>
  <Header onlogout={noop} logoutLabel={bar.logout} ontheme={noop} themeLabel="Theme (sample)" />
  <Header
    name="Sample User"
    profileHref="/profile"
    onlogout={noop}
    logoutLabel={bar.logout}
    ontheme={noop}
    themeLabel="Theme (sample)"
  />
</section>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
    padding: var(--s-4);
    margin-top: var(--s-4);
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

  .note {
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(260px, 1fr));
    gap: var(--s-4);
  }

  .stack {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
  }
</style>
