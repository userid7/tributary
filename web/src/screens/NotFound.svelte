<script>
  import Header from '../parts/Header.svelte'
  import EmptyState from '../ui/EmptyState.svelte'
  import { session, logOut } from '../app/session.svelte.js'
  import { toggleTheme, theme } from '../app/theme.svelte.js'
  import { home as h } from '../app/strings/spaces.js'
  import { bar } from '../app/strings/bar.js'
  import { notFound as t } from '../app/strings/notFound.js'

  // An address that matches no route: the normal header and a way home.
</script>

<Header
  name={session.user?.display_name}
  profileHref="/profile"
  adminHref={session.user?.is_site_admin ? '/admin/users' : undefined}
  adminLabel={bar.admin}
  logoutLabel={h.logout}
  onlogout={logOut}
  ontheme={toggleTheme}
  themeLabel={theme.current === 'dark' ? bar.toLight : bar.toDark}
/>
<main class="main">
  <EmptyState title={t.title} cause={t.cause} action={{ label: t.home, href: '/' }} />
</main>

<style>
  .main {
    padding: var(--main-pad-top) var(--main-pad-x);
    max-width: var(--content-max);
  }

  @media (max-width: 639px) {
    .main {
      padding-left: var(--main-pad-x-mobile);
      padding-right: var(--main-pad-x-mobile);
    }
  }
</style>
