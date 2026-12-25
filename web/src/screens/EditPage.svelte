<script>
  import { onDestroy } from 'svelte'
  import { setDetail } from '../app/titleDetail.svelte.js'
  import Header from '../parts/Header.svelte'
  import SaveBar from '../parts/SaveBar.svelte'
  import Input from '../ui/Input.svelte'
  import Button from '../ui/Button.svelte'
  import FormAlert from '../ui/FormAlert.svelte'
  import EmptyState from '../ui/EmptyState.svelte'
  import ErrorState from '../ui/ErrorState.svelte'
  import Loading from '../ui/Loading.svelte'
  import { api } from '../app/api.js'
  import { go } from '../app/router.svelte.js'
  import { draftSession } from '../app/draftSession.svelte.js'
  import { session, logOut } from '../app/session.svelte.js'
  import { toggleTheme, theme } from '../app/theme.svelte.js'
  import { bar } from '../app/strings/bar.js'
  import { space as sp } from '../app/strings/spaces.js'
  import { pageView as pv } from '../app/strings/pages.js'
  import { edit as pageText, editTicket, toolbar } from '../app/strings/editor.js'
  import { saveState as ss } from '../app/strings/drafts.js'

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
  // The draft on this device and the leave guard (DESIGN 5.6). The editor starts from `initial`: the
  // page's text, or a restored draft's. A restored draft keeps the version it was written on, so a
  // page that changed since goes through the conflict screen instead of being overwritten.
  let ds = $state.raw(null)
  let initial = $state('')
  let restoreKey = $state(0)
  let draftVersion = $state(undefined)
  let baseline = null // what the editor held when it first loaded, to tell a real change
  let touched = false
  let finished = false

  let id = $derived(Number.parseInt(params.page, 10))
  // /s/:key/t/:number/edit is the same screen in ticket mode: ticket words, and it returns to the ticket.
  let isTicket = $derived(Boolean(params.number))
  let t = $derived(isTicket ? { ...pageText, ...editTicket } : pageText)
  let base = $derived(`/s/${encodeURIComponent(params.key)}`)
  let viewHref = $derived(isTicket ? `${base}/t/${params.number}` : page ? `${base}/p/${page.id}-${page.slug}` : base)
  let canEdit = $derived(page?.role === 'admin' || page?.role === 'editor')
  let attach = $derived(page ? { spaceKey: params.key, pageId: page.id, title: page.title, files: page.attachments ?? [] } : undefined)

  async function load(key, pageId, number) {
    if (!number && !Number.isInteger(pageId)) {
      status = 'missing'
      return
    }
    status = 'loading'
    const res = await api.get(`/api/spaces/${encodeURIComponent(key)}/${number ? `tickets/${number}` : `pages/${pageId}`}`)
    if (!res.ok) {
      status = res.status === 404 ? 'missing' : 'error'
      return
    }
    // An old page address of a ticket moves to the ticket's own edit address (no history entry).
    if (!number && res.data.ticket) {
      go(`/s/${encodeURIComponent(key)}/t/${res.data.ticket.number}/edit`, { replace: true })
      return
    }
    page = res.data.page
    title = page.title
    status = 'ready'
    ds?.stop()
    ds = null
    touched = finished = false
    baseline = null
    draftVersion = undefined
    initial = page.markdown
    if (page.role === 'admin' || page.role === 'editor') {
      ds = draftSession({
        user: session.user?.username,
        kind: 'page',
        id: page.id,
        isDirty,
        snapshot: () => ({ text: conflict ? conflict.mine : editor.getMarkdown(), title, baseVersion: draftVersion ?? page.version }),
        same: (d) => d.text === page.markdown && d.title === page.title,
      })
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
    load(params.key, id, params.number)
  })

  // True while the page or the title differs from the last save, or a conflict holds my text.
  const isDirty = () =>
    !finished && Boolean(page && (conflict || title !== page.title || (touched && editor && editor.getMarkdown() !== baseline)))

  $effect(() => {
    if (!editor || baseline !== null) return
    try {
      baseline = editor.getMarkdown()
    } catch {
      baseline = page.markdown
    }
  })

  function change() {
    touched = true
    ds?.mark()
  }

  // Restore puts the draft in: the editor starts again from its text.
  function restoreDraft() {
    const draft = ds.restore()
    title = draft.title ?? title
    draftVersion = draft.baseVersion
    initial = draft.text
    touched = true
    restoreKey++
  }

  onDestroy(() => ds?.stop())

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
      finished = true
      ds?.done()
      const p = res.data.page
      const href = isTicket ? viewHref : `${base}/p/${p.id}-${p.slug}`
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
  // Keep both changes saves the server's merged text the same way.
  async function keepMine(text = conflict.mine) {
    if (keeping) return
    keeping = true
    keepFailed = false
    const res = await send(text, title.trim(), conflict.page.version)
    keeping = false
    keepFailed = !res.ok && res.status !== 409
  }

  // Take their version: their page goes into the editor and nothing is saved.
  function takeTheirs() {
    page = conflict.page
    title = page.title
    conflict = null
    keepFailed = false
    touched = false
    baseline = null
    draftVersion = undefined
    initial = page.markdown
    ds?.clear()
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
    const res = await send(editor.getMarkdown(), name, draftVersion ?? page.version)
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
    <ErrorState title={pv.errorTitle} cause={pv.error} action={{ label: pv.retry, onclick: () => load(params.key, id, params.number) }} />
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
      <Input label={t.title} name="title" autocomplete="off" bind:value={title} error={titleError} oninput={() => ds?.mark()} />
      {#if ds?.offered && editor}
        {#await import('../parts/DraftNotice.svelte') then { default: DraftNotice }}
          <DraftNotice at={ds.offered.savedAt} onrestore={restoreDraft} ondiscard={() => ds.discard()} />
        {/await}
      {/if}
      {#if conflict}
        <ConflictPart
          name={conflict.page.updated_by}
          via={conflict.page.updated_via ?? undefined}
          theirs={conflict.theirs}
          yours={conflict.yours}
          mine={conflict.mine}
          merged={conflict.merged}
          busy={keeping}
          failed={keepFailed}
          onkeep={() => keepMine()}
          onboth={() => keepMine(conflict.merged)}
          ontake={takeTheirs}
        />
      {:else if EditorPart}
        {#key restoreKey}
          <EditorPart bind:this={editor} markdown={initial} labels={toolbar} spaceKey={params.key} {attach} {mentions} ticket={isTicket} onchange={change} />
        {/key}
      {:else if editorFailed}
        <ErrorState title={t.editorFailTitle} cause={t.editorFail} />
      {:else}
        <Loading variant="rows" label={t.loadingEditor} />
      {/if}
      <Input label={t.summary} name="summary" autocomplete="off" hint={t.summaryHint} bind:value={summary} />
      {#if !conflict}
        <SaveBar>
          <Button type="submit" variant="primary" loading={busy} disabled={!editor}>{busy ? t.saving : t.save}</Button>
          <Button href={viewHref}>{t.cancel}</Button>
          <p class="state" role="status">{ds && ds.state !== 'clean' ? ss[ds.state] : ''}</p>
        </SaveBar>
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
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-3);
  }

  .state {
    margin: 0;
    font-size: var(--t-small);
    line-height: var(--t-small-lh);
    color: var(--ink-muted);
  }

  @media (max-width: 639px) {
    .main {
      padding-left: var(--main-pad-x-mobile);
      padding-right: var(--main-pad-x-mobile);
    }
  }
</style>
