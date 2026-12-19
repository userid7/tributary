<script>
  import Header from '../parts/Header.svelte'
  import WatchedPages from '../parts/WatchedPages.svelte'
  import { pushToast } from '../ui/toast.svelte.js'
  import { api } from '../app/api.js'
  import { session, logOut } from '../app/session.svelte.js'
  import { toggleTheme, theme } from '../app/theme.svelte.js'
  import { notifySettings as t } from '../app/strings/notifySettings.js'
  import { bar } from '../app/strings/bar.js'

  let status = $state('loading')
  let pages = $state([])

  const byTitle = (a, b) => a.title.localeCompare(b.title, 'en', { sensitivity: 'base' })
  const watchUrl = (p) => `/api/spaces/${encodeURIComponent(p.space_key)}/pages/${p.id}/watch`

  async function load() {
    status = 'loading'
    const [res, spaces] = await Promise.all([api.get('/api/me/watches'), api.get('/api/spaces')])
    if (!res.ok) {
      status = 'error'
      return
    }
    // The watch list carries the space key only; the space name comes from the spaces list when it loads.
    const names = new Map((spaces.ok ? spaces.data.spaces : []).map((s) => [s.key, s.name]))
    pages = res.data.pages.map((p) => ({
      ...p,
      space_name: names.get(p.space_key) ?? p.space_key,
      href: `/s/${encodeURIComponent(p.space_key)}/p/${p.id}-${p.slug}`,
    }))
    status = 'ready'
  }

  async function unwatch(p) {
    const res = await api.delete(watchUrl(p))
    if (!res.ok) return pushToast({ message: t.failed })
    pages = pages.filter((x) => x.id !== p.id)
    pushToast({ message: t.stopped(p.title), action: { label: t.watchAgain, onclick: () => rewatch(p) } })
  }

  async function rewatch(p) {
    const res = await api.put(watchUrl(p))
    if (!res.ok) return pushToast({ message: t.failed })
    pages = [...pages.filter((x) => x.id !== p.id), p].sort(byTitle)
  }

  load()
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
  <div class="column">
    <h1 class="heading">{t.heading}</h1>
    <p class="intro">{t.intro}</p>
    <WatchedPages {status} {pages} onunwatch={unwatch} onretry={load} />
  </div>
</main>

<style>
  .main {
    padding: var(--main-pad-top) var(--main-pad-x);
  }

  .column {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
    max-width: var(--content-max);
  }

  .heading {
    margin: 0;
    font-size: var(--t-h3);
    line-height: var(--t-h3-lh);
    font-weight: 600;
  }

  .intro {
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
