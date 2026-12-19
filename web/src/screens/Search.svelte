<script>
  import { onDestroy, untrack } from 'svelte'
  import Header from '../parts/Header.svelte'
  import SearchResults from '../parts/SearchResults.svelte'
  import SearchField from '../ui/SearchField.svelte'
  import Button from '../ui/Button.svelte'
  import { api } from '../app/api.js'
  import { route, go } from '../app/router.svelte.js'
  import { session, logOut } from '../app/session.svelte.js'
  import { toggleTheme, theme } from '../app/theme.svelte.js'
  import { hasSearchTerm } from '../app/searchRanges.js'
  import { bar } from '../app/strings/bar.js'
  import { search as t } from '../app/strings/search.js'

  let query = $state('')
  let space = $state('')
  let spaces = $state([])
  let status = $state('idle')
  let results = $state([])
  let comments = $state([])
  let hasMore = $state(false)
  let exact = $state(false)
  let correctedQuery = $state(null)
  let originalQuery = $state(null)
  let partial = $state(false)

  let timer = null
  let seq = 0
  let lastSearch = null

  function searchUrl(q, sp, ex) {
    const params = new URLSearchParams()
    if (q.trim()) params.set('q', q.trim())
    if (sp) params.set('space', sp)
    if (ex) params.set('exact', '1')
    const qs = params.toString()
    return qs ? `/search?${qs}` : '/search'
  }

  async function loadSpaces() {
    const res = await api.get('/api/spaces')
    if (res.ok) spaces = res.data.spaces
  }

  async function runSearch(q, sp, ex = false) {
    const id = ++seq
    if (!hasSearchTerm(q)) {
      results = []
      comments = []
      hasMore = false
      correctedQuery = originalQuery = null
      partial = false
      status = 'idle'
      return
    }
    status = 'loading'
    const params = new URLSearchParams({ q: q.trim() })
    if (sp) params.set('space', sp)
    if (ex) params.set('exact', '1')
    const res = await api.get(`/api/search?${params.toString()}`)
    if (id !== seq) return
    if (res.ok) {
      results = res.data.results
      comments = res.data.comments ?? []
      hasMore = Boolean(res.data.has_more)
      correctedQuery = res.data.corrected_query ?? null
      originalQuery = res.data.original_query ?? null
      partial = Boolean(res.data.partial)
      status = 'ready'
    } else {
      status = 'error'
    }
  }

  function applyUrlAndSearch(q, sp, replace = true) {
    const next = searchUrl(q, sp, exact)
    const targetSearch = next.includes('?') ? next.slice(next.indexOf('?')) : ''
    lastSearch = targetSearch
    go(next, { replace })
    runSearch(q, sp, exact)
  }

  function onInput() {
    clearTimeout(timer)
    exact = false
    timer = setTimeout(() => {
      applyUrlAndSearch(query, space, true)
    }, 150)
  }

  function searchOriginal() {
    exact = true
    applyUrlAndSearch(originalQuery ?? query, space, false)
  }

  function onSubmit(raw) {
    clearTimeout(timer)
    exact = false
    query = raw ?? query
    applyUrlAndSearch(query, space, false)
  }

  function onSpaceChange(nextSpace) {
    clearTimeout(timer)
    space = nextSpace
    applyUrlAndSearch(query, space, false)
  }

  function clearSpace() {
    onSpaceChange('')
  }

  loadSpaces()

  $effect(() => {
    const current = route.search
    if (current === lastSearch) return
    lastSearch = current
    const params = new URLSearchParams(current)
    const q = params.get('q') ?? ''
    const sp = params.get('space') ?? ''
    const ex = params.get('exact') === '1'
    untrack(() => {
      clearTimeout(timer)
      query = q
      space = sp
      exact = ex
      runSearch(q, sp, ex)
    })
  })

  onDestroy(() => clearTimeout(timer))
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
  <div class="col">
    <h1 class="heading">{t.heading}</h1>
    <form class="form" onsubmit={(e) => { e.preventDefault(); onSubmit(query) }}>
      <div class="field">
        <SearchField
          label={t.queryLabel}
          placeholder={t.queryPlaceholder}
          shortcut=""
          bind:value={query}
          oninput={onInput}
          onsubmit={onSubmit}
        />
      </div>
      <Button type="submit" variant="primary">{t.submit}</Button>
    </form>

    <SearchResults
      {status}
      {query}
      {space}
      {spaces}
      {results}
      {comments}
      {hasMore}
      {correctedQuery}
      {originalQuery}
      {partial}
      onsearchoriginal={searchOriginal}
      onspacechange={onSpaceChange}
      onclearspace={clearSpace}
      onretry={() => runSearch(query, space, exact)}
    />
  </div>
</main>

<style>
  .main {
    padding: var(--main-pad-top) var(--main-pad-x);
  }

  .col {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
    max-width: var(--content-max);
  }

  .heading {
    margin: 0;
    font-size: var(--t-h2);
    line-height: var(--t-h2-lh);
    letter-spacing: var(--t-h2-ls);
    font-weight: 700;
  }

  .form {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-2);
  }

  .field {
    flex: 1;
    min-width: var(--menu-min-w);
  }

  @media (max-width: 639px) {
    .main {
      padding-left: var(--main-pad-x-mobile);
      padding-right: var(--main-pad-x-mobile);
    }
  }
</style>
