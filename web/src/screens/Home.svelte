<script>
  import Header from '../parts/Header.svelte'
  import { session, logOut } from '../app/session.svelte.js'
  import { toggleTheme, theme } from '../app/theme.svelte.js'
  import { home as t } from '../app/strings/login.js'
  import { bar } from '../app/strings/account.js'
</script>

<Header
  name={session.user?.display_name}
  profileHref="/profile"
  logoutLabel={t.logout}
  onlogout={logOut}
  ontheme={toggleTheme}
  themeLabel={theme.current === 'dark' ? bar.toLight : bar.toDark}
/>
<main class="main">
  <h1 class="heading">{t.heading}</h1>
  <p class="empty">{session.user?.is_site_admin ? t.emptyAdmin : t.emptyMember}</p>
</main>

<style>
  .main {
    padding: var(--main-pad-top) var(--main-pad-x);
  }

  .heading {
    margin: 0 0 var(--s-3);
    font-size: var(--t-h3);
    line-height: var(--t-h3-lh);
    font-weight: 600;
  }

  .empty {
    margin: 0;
    color: var(--ink-muted);
  }

  @media (max-width: 639px) {
    .main {
      padding-left: var(--main-pad-x-mobile);
      padding-right: var(--main-pad-x-mobile);
    }
  }
</style>
