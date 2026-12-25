<script>
  import Header from '../parts/Header.svelte'
  import EmptyState from '../ui/EmptyState.svelte'
  import { session, logOut } from '../app/session.svelte.js'
  import { toggleTheme, theme } from '../app/theme.svelte.js'
  import { home as h } from '../app/strings/home.js'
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
    padding: var(--page-top) var(--page-x);
    max-width: var(--content-max);
  }
</style>
