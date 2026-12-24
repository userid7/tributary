<script>
  import { onDestroy } from 'svelte'
  import Header from '../parts/Header.svelte'
  import SpaceTree from '../parts/SpaceTree.svelte'
  import Input from '../ui/Input.svelte'
  import Button from '../ui/Button.svelte'
  import EmptyState from '../ui/EmptyState.svelte'
  import Loading from '../ui/Loading.svelte'
  import { api } from '../app/api.js'
  import { go } from '../app/router.svelte.js'
  import { draftSession } from '../app/draftSession.svelte.js'
  import { session, logOut } from '../app/session.svelte.js'
  import { invalidateTree } from '../app/spaceTree.svelte.js'
  import { toggleTheme, theme } from '../app/theme.svelte.js'
  import { bar } from '../app/strings/bar.js'
  import { space as sp } from '../app/strings/spaces.js'
  import { pageView as pv, create as t } from '../app/strings/pages.js'
  import { saveState as ss } from '../app/strings/drafts.js'

  let { params } = $props()

  let status = $state('loading')
  let space = $state(null)
  let parent = $state(null)
  let title = $state('')
  // The same rich editor as Edit, in its own chunk (never part of this screen's first load).
  let EditorPart = $state(null)
  let editor = $state(null)
  let toolbar = $state(null)
  let editorFailed = $state(false)
  let mentions = $state(undefined)
  let titleError = $state(undefined)
  let alert = $state(undefined)
  let FormAlert = $state(null)
  // "Start from" (its own chunk): a template fills the editor; `typed` is text the person wrote since.
  let StartFrom = $state(null)
  let typed = false
  let fromTemplate = false
  let busy = $state(false)
  // The draft on this device and the leave guard (DESIGN 5.6). The editor starts from `initial`.
  let ds = $state.raw(null)
  let initial = $state('')
  let restoreKey = $state(0)
  let form = $state(null)
  let prefill = '' // the title `?title=` put in, which is not typed text
  let touched = false
  let finished = false

  let base = $derived(`/s/${encodeURIComponent(params.key)}`)
  let canEdit = $derived(space?.role === 'admin' || space?.role === 'editor')

  // `?parent=ID` puts the page under that page; its title comes from loading it.
  async function load(key) {
    status = 'loading'
    const res = await api.get(`/api/spaces/${encodeURIComponent(key)}`)
    if (!res.ok) {
      status = res.status === 404 ? 'missing' : 'error'
      return
    }
    space = res.data.space
    const query = new URLSearchParams(location.search)
    title = prefill = query.get('title') ?? ''
    const pid = query.get('parent')
    if (pid && space.role !== 'viewer') {
      const p = await api.get(`/api/spaces/${encodeURIComponent(key)}/pages/${encodeURIComponent(pid)}`)
      if (p.ok) parent = p.data.page
    }
    status = 'ready'
    ds?.stop()
    ds = null
    touched = finished = false
    initial = ''
    if (space.role !== 'viewer') {
      loadEditor(key)
      import('../parts/StartFrom.svelte').then((m) => (StartFrom = m.default))
      ds = draftSession({
        user: session.user?.username,
        kind: 'newpage',
        id: `${key}:${pid ?? 'root'}`,
        isDirty,
        snapshot: () => ({ text: editor.getMarkdown(), title }),
        same: (d) => !d.text.trim() && d.title === prefill,
      })
    }
  }

  // True while there is typed text: a title other than the prefilled one, or anything in the editor.
  const isDirty = () => !finished && (title !== prefill || Boolean(touched && editor && editor.getMarkdown().trim()))

  function change() {
    touched = typed = true
    ds?.mark()
  }

  function restoreDraft() {
    const draft = ds.restore()
    title = draft.title ?? title
    initial = draft.text
    touched = true
    restoreKey++
  }

  function pickTemplate(text) {
    initial = text
    fromTemplate = Boolean(text)
    touched = Boolean(text)
    typed = false
    restoreKey++
    ds?.mark()
  }

  onDestroy(() => ds?.stop())

  // A new page opens in its Title field.
  $effect(() => {
    form?.elements.namedItem('title')?.focus()
  })

  // The editor, its labels and the @ picker's lookups. `?title=` prefills the title (a missing
  // [[link]] on a page leads here).
  function loadEditor(key) {
    editorFailed = false
    Promise.all([import('../editor/Editor.svelte'), import('../app/strings/editor.js')]).then(
      ([m, strings]) => {
        toolbar = strings.toolbar
        EditorPart = m.default
      },
      () => (editorFailed = true),
    )
    import('../app/mentions.js').then(({ findPeople, spaceNameOf }) => {
      const search = (query) => findPeople(key, query, session.user?.username)
      mentions = { search, spaceName: key }
      spaceNameOf(key).then((spaceName) => (mentions = { search, spaceName }))
    })
  }

  $effect(() => {
    load(params.key)
  })

  async function submit(event) {
    event.preventDefault()
    if (busy || !editor) return
    alert = undefined
    const name = title.trim()
    titleError = !name ? t.titleMissing : name.length > 200 ? t.titleLong : undefined
    if (titleError) return
    busy = true
    const res = await api.post(`/api/spaces/${encodeURIComponent(params.key)}/pages`, {
      title: name,
      markdown: editor.getMarkdown().trim(), // no original to keep: drop the empty paragraph Tiptap adds at the end
      parent_id: parent?.id ?? null,
      template_date: fromTemplate ? new Date().toLocaleDateString('sv-SE') : undefined, // the server fills {{date}} and the other placeholders
    })
    busy = false
    if (res.ok) {
      finished = true
      ds?.done()
      const p = res.data.page
      invalidateTree(params.key)
      go(`${base}/p/${p.id}-${p.slug}`)
    } else if (res.status === 422) {
      titleError = res.message
    } else {
      FormAlert ??= (await import('../ui/FormAlert.svelte')).default
      alert = { title: t.failTitle, message: t.fail }
    }
  }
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
  {#if status !== 'missing'}
    <SpaceTree key={params.key} {canEdit} />
  {/if}
  <main class="main">
  {#if status === 'loading'}
    <Loading variant="rows" label={t.loading} />
  {:else if status === 'missing'}
    <EmptyState title={pv.notFoundTitle} cause={pv.notFound} action={{ label: sp.home, href: '/' }} />
  {:else if status === 'error'}
    {#await import('../ui/ErrorState.svelte') then { default: ErrorState }}
      <ErrorState title={sp.errorTitle} cause={sp.error} action={{ label: pv.retry, onclick: () => load(params.key) }} />
    {/await}
  {:else if space.role === 'viewer'}
    <EmptyState title={t.deniedTitle} cause={t.denied} action={{ label: pv.backToSpace, href: base }} />
  {:else}
    <form class="form" bind:this={form} onsubmit={submit} novalidate>
      <h1 class="heading">{t.heading}</h1>
      {#if parent}<p class="under">{t.underParent(parent.title)}</p>{/if}
      {#if alert && FormAlert}<FormAlert title={alert.title} message={alert.message} />{/if}
      <Input label={t.title} name="title" autocomplete="off" bind:value={title} error={titleError} oninput={() => ds?.mark()} />
      {#if StartFrom}<StartFrom spaceKey={params.key} typed={() => typed && Boolean(editor?.getMarkdown().trim())} onpick={pickTemplate} />{/if}
      {#if ds?.offered && editor}
        {#await import('../parts/DraftNotice.svelte') then { default: DraftNotice }}
          <DraftNotice at={ds.offered.savedAt} onrestore={restoreDraft} ondiscard={() => ds.discard()} />
        {/await}
      {/if}
      {#if EditorPart}
        {#key restoreKey}
          <EditorPart bind:this={editor} markdown={initial} labels={toolbar} spaceKey={params.key} {mentions} onchange={change} />
        {/key}
      {:else if editorFailed}
        {#await import('../ui/ErrorState.svelte') then { default: ErrorState }}
          <ErrorState title={t.editorFailTitle} cause={t.editorFail} action={{ label: pv.retry, onclick: () => loadEditor(params.key) }} />
        {/await}
      {:else}
        <Loading variant="rows" label={t.loadingEditor} />
      {/if}
      <div class="actions">
        <Button type="submit" variant="primary" loading={busy} disabled={!editor}>{busy ? t.busy : t.submit}</Button>
        <Button href={parent ? `${base}/p/${parent.id}-${parent.slug}` : base}>{t.cancel}</Button>
        <p class="state" role="status">{ds && ds.state !== 'clean' ? ss[ds.state] : ''}</p>
      </div>
    </form>
  {/if}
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

  .under {
    margin: 0;
    font-size: var(--t-small);
    color: var(--ink-muted);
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

  @media (max-width: 1023px) {
    .space-shell {
      flex-direction: column;
    }
  }

  @media (max-width: 639px) {
    .main {
      padding-left: var(--main-pad-x-mobile);
      padding-right: var(--main-pad-x-mobile);
    }
  }
</style>
