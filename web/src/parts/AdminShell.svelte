<script>
  import Header from './Header.svelte'
  import AdminNav from './AdminNav.svelte'
  import EmptyState from '../ui/EmptyState.svelte'
  import { session, logOut } from '../app/session.svelte.js'
  import { theme, toggleTheme } from '../app/theme.svelte.js'
  import { bar } from '../app/strings/bar.js'
  import { nav as t } from '../app/strings/admin.js'

  let { current = 'users', children } = $props()

  // Without sign-in (no-login mode) the Users and Groups screens do not exist.
  let hidden = $derived(session.noLogin && (current === 'users' || current === 'groups'))
  let isAdmin = $derived(Boolean(session.user?.is_site_admin) && !hidden)
  let items = $derived([
    { id: 'users', label: t.users, href: '/admin/users' },
    { id: 'groups', label: t.groups, href: '/admin/groups' },
    { id: 'spaces', label: t.spaces, href: '/admin/spaces' },
    { id: 'audit', label: t.audit, href: '/admin/audit' },
  ].slice(session.noLogin ? 2 : 0))
</script>

<Header
  name={session.user?.display_name}
  profileHref="/profile"
  adminHref={isAdmin ? '/admin/users' : undefined}
  adminLabel={bar.admin}
  logoutLabel={bar.logout}
  onlogout={logOut}
  ontheme={toggleTheme}
  themeLabel={theme.current === 'dark' ? bar.toLight : bar.toDark}
/>

{#if isAdmin}
  <div class="shell">
    <AdminNav {items} {current} label={t.label} backHref="/" backLabel={t.back} />
    <main class="main">
      {@render children()}
    </main>
  </div>
{:else}
  <main class="missing">
    <EmptyState title={t.notFoundTitle} cause={t.notFound} action={{ label: t.home, href: '/' }} />
  </main>
{/if}

<style>
  .shell {
    display: flex;
    min-height: calc(100vh - var(--header-h));
  }

  .main {
    flex: 1;
    min-width: 0;
    padding: var(--main-pad-top) var(--main-pad-x);
  }

  .missing {
    padding: var(--main-pad-top) var(--main-pad-x);
  }

  @media (max-width: 859px) {
    .shell {
      flex-direction: column;
    }

    .main,
    .missing {
      padding-left: var(--main-pad-x-mobile);
      padding-right: var(--main-pad-x-mobile);
    }
  }
</style>
