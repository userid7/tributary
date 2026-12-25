<script>
  import Header from '../parts/Header.svelte'
  import ConnectFlow from '../parts/ConnectFlow.svelte'
  import ReadonlyField from '../ui/ReadonlyField.svelte'
  import { keys } from '../app/strings/apikeys.js'
  import Button from '../ui/Button.svelte'
  import { session, logOut } from '../app/session.svelte.js'
  import { theme, toggleTheme } from '../app/theme.svelte.js'
  import { bar } from '../app/strings/bar.js'
  import { connect as t } from '../app/strings/connect.js'
</script>

<Header
  name={session.user?.display_name}
  profileHref="/profile"
  adminHref={session.user?.is_site_admin ? '/admin/users' : undefined}
  adminLabel={bar.admin}
  logoutLabel={bar.logout}
  onlogout={logOut}
  ontheme={toggleTheme}
  themeLabel={theme.current === 'dark' ? bar.toLight : bar.toDark}
/>
<main class="main">
  <div><Button variant="ghost" href="/profile">{t.back}</Button></div>
  <h1 class="heading">{t.title}</h1>
  {#if session.noLogin}
    <ReadonlyField label={keys.noLoginLabel} value={keys.noLoginCommand(session.user?.username)} hint={keys.noLoginHint} mono />
  {:else}
    <ConnectFlow person={session.user?.display_name} />
  {/if}
</main>

<style>
  .main {
    padding: var(--main-pad-top) var(--main-pad-x);
    max-width: var(--content-max);
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
  }

  .heading {
    margin: 0;
    font-size: var(--t-h3);
    line-height: var(--t-h3-lh);
    font-weight: 600;
  }

  @media (max-width: 639px) {
    .main {
      padding-left: var(--main-pad-x-mobile);
      padding-right: var(--main-pad-x-mobile);
    }
  }
</style>
