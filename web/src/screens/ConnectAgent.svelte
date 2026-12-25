<script>
  import Header from '../parts/Header.svelte'
  import ConnectFlow from '../parts/ConnectFlow.svelte'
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
  <ConnectFlow person={session.user?.display_name} />
</main>

<style>
  .main {
    padding: var(--page-top) var(--page-x);
    max-width: var(--content-max);
    display: flex;
    flex-direction: column;
    gap: var(--block-gap);
  }

  .main > :global(div:first-child > a) {
    margin-left: calc(-1 * var(--s-3));
  }

  .heading {
    margin: 0;
    font-size: var(--t-h3);
    line-height: var(--t-h3-lh);
    font-weight: 600;
  }
</style>
