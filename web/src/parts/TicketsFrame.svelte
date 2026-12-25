<script>
  import Header from './Header.svelte'
  import SpaceTree from './SpaceTree.svelte'
  import { session, logOut } from '../app/session.svelte.js'
  import { toggleTheme, theme } from '../app/theme.svelte.js'
  import { bar } from '../app/strings/bar.js'
  import { space as sp } from '../app/strings/spaces.js'

  // The frame of the board, backlog and sprint report: the header, the space's page tree and the main column.
  let { spaceKey, canEdit = false, tree = true, children } = $props()
</script>

<Header
  name={session.user?.display_name}
  profileHref="/profile"
  adminHref={session.user?.is_site_admin ? '/admin/users' : undefined}
  adminLabel={bar.admin}
  logoutLabel={sp.logout}
  onlogout={logOut}
  ontheme={toggleTheme}
  themeLabel={theme.current === 'dark' ? bar.toLight : bar.toDark}
/>
<div class="space-shell">
  {#if tree}<SpaceTree key={spaceKey} {canEdit} />{/if}
  <main class="main">
    {@render children?.()}
  </main>
</div>

<style>
  .space-shell {
    display: flex;
    min-height: calc(100vh - var(--header-h));
  }

  .main {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: var(--block-gap);
    padding: var(--page-top) var(--page-x);
  }

  @media (max-width: 1023px) {
    .space-shell {
      flex-direction: column;
    }
  }
</style>
