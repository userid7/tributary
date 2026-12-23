<script>
  import { setDetail } from '../app/titleDetail.svelte.js'
  import Header from '../parts/Header.svelte'
  import Input from '../ui/Input.svelte'
  import Button from '../ui/Button.svelte'
  import FormAlert from '../ui/FormAlert.svelte'
  import EmptyState from '../ui/EmptyState.svelte'
  import ErrorState from '../ui/ErrorState.svelte'
  import Loading from '../ui/Loading.svelte'
  import { api } from '../app/api.js'
  import { go } from '../app/router.svelte.js'
  import { session, logOut } from '../app/session.svelte.js'
  import { toggleTheme, theme } from '../app/theme.svelte.js'
  import { bar } from '../app/strings/bar.js'
  import { space as sp } from '../app/strings/spaces.js'
  import { pageView as pv } from '../app/strings/pages.js'
  import { edit as t, toolbar } from '../app/strings/editor.js'

  let { params } = $props()

  let status = $state('loading')
  let page = $state(null)
  let title = $state('')
  let summary = $state('')
  let titleError = $state(undefined)
  let alert = $state(undefined)
  let busy = $state(false)
  let editorFailed = $state(false)
  // Tiptap is its own chunk: it loads only here, after the page, never on the first load.
  let EditorPart = $state(null)
  let editor = $state(null)
  // Save conflict (ticket 21): the server's 409 body plus the text the user was writing.
  let conflict = $state(null)
  let ConflictPart = $state(null)
  let keeping = $state(false)
  let keepFailed = $state(false)
  // The @ picker and the after-save warning load with the editor, not with this screen.
  let mentions = $state(undefined)
  let saved = $state(null) // { href, people, spaceName, WarningPart, text }

  let id = $derived(Number.parseInt(params.page, 10))
  let base = $derived(`/s/${encodeURIComponent(params.key)}`)
  let viewHref = $derived(page ? `${base}/p/${page.id}-${page.slug}` : base)
  let canEdit = $derived(page?.role === 'admin' || page?.role === 'editor')
  let attach = $derived(page ? { spaceKey: params.key, pageId: page.id, title: page.title, files: page.attachments ?? [] } : undefined)

  async function load(key, pageId) {
    if (!Number.isInteger(pageId)) {
      status = 'missing'
      return
    }
    status = 'loading'
    const res = await api.get(`/api/spaces/${encodeURIComponent(key)}/pages/${pageId}`)
    if (!res.ok) {
      status = res.status === 404 ? 'missing' : 'error'
      return
    }
    page = res.data.page
    title = page.title
    status = 'ready'
    if (page.role === 'admin' || page.role === 'editor') {
      import('../editor/Editor.svelte').then(
        (m) => (EditorPart = m.default),
        () => (editorFailed = true),
      )
      import('../app/mentions.js').then(({ findPeople, spaceNameOf }) => {
        const search = (query) => findPeople(key, query, session.user?.username)
        mentions = { search, spaceName: key }
        spaceNameOf(key).then((spaceName) => (mentions = { search, spaceName }))
      })
    }
  }

  $effect(() => {
    load(params.key, id)
  })

  // Shows the conflict screen in place of the editor; nothing is saved or dropped yet.
  async function showConflict(mine, body) {
    if (!ConflictPart) {
      try {
        ConflictPart = (await import('../parts/ConflictPanel.svelte')).default
      } catch {
        alert = { title: t.staleTitle, message: t.stale }
        return
      }
    }
    conflict = { mine, ...body }
  }

  async function send(markdown, name, baseVersion) {
    const res = await api.put(`/api/spaces/${encodeURIComponent(params.key)}/pages/${page.id}`, {
      title: name,
      markdown,
      summary: summary.trim(),
      base_version: baseVersion,
    })
    if (res.ok) {
      const p = res.data.page
      const href = `${base}/p/${p.id}-${p.slug}`
      const missing = res.data.mentions_without_access ?? []
      if (missing.length > 0) await showSaved(href, missing)
      else go(href)
    } else if (res.status === 409) {
      if (res.conflict) await showConflict(markdown, res.conflict)
      else alert = { title: t.staleTitle, message: t.stale }
    }
    return res
  }

  // Someone mentioned in the text cannot see the space: say so before leaving the editor.
  async function showSaved(href, usernames) {
    const [{ default: WarningPart }, { namePeople, spaceNameOf }, { comments: text }] = await Promise.all([
      import('../parts/MentionWarning.svelte'),
      import('../app/mentions.js'),
      import('../app/strings/comments.js'),
    ])
    const [people, spaceName] = await Promise.all([namePeople(params.key, usernames), spaceNameOf(params.key)])
    saved = { href, people, spaceName, WarningPart, text }
  }

  // Keep my text: saved on top of theirs, as a new version, because the user chose it.
  async function keepMine() {
    if (keeping) return
    keeping = true
    keepFailed = false
    const res = await send(conflict.mine, title.trim(), conflict.page.version)
    keeping = false
    keepFailed = !res.ok && res.status !== 409
  }

  // Take their version: their page goes into the editor and nothing is saved.
  function takeTheirs() {
    page = conflict.page
    title = page.title
    conflict = null
    keepFailed = false
  }

  async function save(event) {
    event.preventDefault()
    if (busy || !editor) return
    alert = undefined
    const name = title.trim()
    titleError = !name ? t.titleMissing : name.length > 200 ? t.titleLong : undefined
    if (titleError) return
    // An upload still in the text would save without its link: wait for it, like the comment box does.
    const pending = editor.pendingUpload()
    if (pending) {
      alert = { title: t.uploadPendingTitle, message: t.uploadPending(pending) }
      return
    }
    busy = true
    const res = await send(editor.getMarkdown(), name, page.version)
    busy = false
    if (res.ok || res.status === 409) return
    if (res.status === 422) {
      titleError = res.message
    } else {
      alert = { title: t.failTitle, message: t.fail }
    }
  }

  // The tab title names the page.
  $effect(() => {
    if (page) setDetail(page.title)
  })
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
<main class="main">
  {#if status === 'loading'}
    <Loading variant="rows" label={t.loading} />
  {:else if status === 'missing'}
    <EmptyState title={pv.notFoundTitle} cause={pv.notFound} action={{ label: pv.backToSpace, href: base }} />
  {:else if status === 'error'}
    <ErrorState title={pv.errorTitle} cause={pv.error} action={{ label: pv.retry, onclick: () => load(params.key, id) }} />
  {:else if !canEdit}
    <EmptyState title={t.deniedTitle} cause={t.denied} action={{ label: pv.backToSpace, href: viewHref }} />
  {:else if saved}
    <div class="form">
      <h1 class="heading">{saved.text.saved.title}</h1>
      <saved.WarningPart people={saved.people} spaceName={saved.spaceName} context="save" done />
      <div class="actions">
        <Button variant="primary" href={saved.href}>{saved.text.saved.open}</Button>
      </div>
    </div>
  {:else}
    <form class="form" onsubmit={save} novalidate>
      <h1 class="heading">{t.heading}</h1>
      {#if alert}<FormAlert title={alert.title} message={alert.message} />{/if}
      <Input label={t.title} name="title" autocomplete="off" bind:value={title} error={titleError} />
      {#if conflict}
        <ConflictPart
          name={conflict.page.updated_by}
          via={conflict.page.updated_via ?? undefined}
          theirs={conflict.theirs}
          yours={conflict.yours}
          mine={conflict.mine}
          busy={keeping}
          failed={keepFailed}
          onkeep={keepMine}
          ontake={takeTheirs}
        />
      {:else if EditorPart}
        <EditorPart bind:this={editor} markdown={page.markdown} labels={toolbar} spaceKey={params.key} {attach} {mentions} />
      {:else if editorFailed}
        <ErrorState title={t.editorFailTitle} cause={t.editorFail} />
      {:else}
        <Loading variant="rows" label={t.loadingEditor} />
      {/if}
      <Input label={t.summary} name="summary" autocomplete="off" hint={t.summaryHint} bind:value={summary} />
      {#if !conflict}
        <div class="actions">
          <Button type="submit" variant="primary" loading={busy} disabled={!editor}>{busy ? t.saving : t.save}</Button>
          <Button href={viewHref}>{t.cancel}</Button>
        </div>
      {/if}
    </form>
  {/if}
</main>

<style>
  .main {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
    padding: var(--main-pad-top) var(--main-pad-x);
  }

  .form {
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

  .actions {
    display: flex;
    gap: var(--s-3);
  }

  @media (max-width: 639px) {
    .main {
      padding-left: var(--main-pad-x-mobile);
      padding-right: var(--main-pad-x-mobile);
    }
  }
</style>
