<script>
  import BellLink from './BellLink.svelte'
  import { notices, refreshUnread, watchUnread } from '../app/notifications.svelte.js'
  import { route } from '../app/router.svelte.js'

  // The bell with its count, loaded by App once signed in (like the header search) so no first load pays for it.
  $effect(() => {
    route.path // a route change reads the count again
    refreshUnread()
  })
  $effect(watchUnread)
</script>

<BellLink count={notices.unread} current={route.path === '/inbox'} />
