import { describe, it, expect, beforeEach, vi } from 'vitest'
import { render, screen, fireEvent, waitFor, within } from '@testing-library/svelte'
import App from '../App.svelte'
import { route } from '../app/router.svelte.js'
import { session } from '../app/session.svelte.js'
import { clearTreeCache } from '../app/spaceTree.svelte.js'
import { clearToasts } from '../ui/toast.svelte.js'
import { relativeTime } from '../app/time.js'

const json = (status, body) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })
const user = { id: 2, username: 'bob', display_name: 'Bob', is_site_admin: false }

function visit(path) {
  history.replaceState(null, '', path)
  route.path = location.pathname
}

function as(handler) {
  session.status = 'in'
  session.user = user
  globalThis.fetch = vi.fn(async (url, init) => (url === '/api/me' ? json(200, { user }) : handler(url, init)) ?? json(404, { code: 'not_found', message: 'x' }))
}

const page = (over = {}) => ({
  id: 7,
  space_key: 'eng',
  parent_id: 3,
  title: 'Deploys',
  slug: 'deploys',
  version: 4,
  markdown: 'Hello',
  html: '<p>Hello world</p>',
  role: 'editor',
  breadcrumbs: [{ id: 3, title: 'Runbooks', slug: 'runbooks' }],
  updated_by: 'Alice',
  updated_via: 'Claude Code',
  updated_at: Math.floor(Date.now() / 1000) - 7200,
  headings: [],
  linked_from: [],
  mentioned_in: [],
  ...over,
})

describe('relativeTime', () => {
  it('words the distance', () => {
    expect(relativeTime(0, 7200)).toBe('2 hours ago')
    expect(relativeTime(100, 100)).toBe('now')
  })
})

describe('Page view', () => {
  beforeEach(() => {
    clearTreeCache()
    clearToasts()
    visit('/s/eng/p/7-deploys')
  })

  it('shows breadcrumbs, actor line with version and the rendered content', async () => {
    as((url) => url === '/api/spaces/eng/pages/7' && json(200, { page: page() }))
    render(App)
    expect(await screen.findByRole('heading', { name: 'Deploys' })).toBeTruthy()
    const nav = screen.getByRole('navigation', { name: 'Breadcrumbs' })
    expect(within(nav).getByRole('link', { name: 'Runbooks' }).getAttribute('href')).toBe('/s/eng/p/3-runbooks')
    expect(within(nav).getByText('Deploys').getAttribute('aria-current')).toBe('page')
    expect(screen.getByText('Edited by Alice')).toBeTruthy()
    expect(
      await screen.findByRole('button', { name: "Made by Claude Code with Alice's API key." }),
    ).toBeTruthy()
    expect(screen.getByText('v4')).toBeTruthy()
    expect(screen.getByText('2 hours ago')).toBeTruthy()
    expect(screen.getByText('Hello world')).toBeTruthy()
  })

  it('editors get a New page link under this page; viewers get no controls', async () => {
    as(() => json(200, { page: page() }))
    const { unmount } = render(App)
    // The title row's actions are a lazy part; the sidebar has its own New page link, so find ours by its address.
    expect(await screen.findByRole('button', { name: 'Move to' })).toBeTruthy()
    expect(screen.getAllByRole('link', { name: 'New page' }).some((a) => a.getAttribute('href') === '/s/eng/new?parent=7')).toBe(true)
    expect(screen.getByRole('button', { name: 'Move to trash' })).toBeTruthy()
    unmount()
    as(() => json(200, { page: page({ role: 'viewer' }) }))
    render(App)
    await screen.findByRole('heading', { name: 'Deploys' })
    expect(screen.queryByRole('link', { name: 'New page' })).toBeNull()
    expect(screen.queryByRole('button', { name: 'Move to' })).toBeNull()
    expect(screen.queryByRole('button', { name: 'Move to trash' })).toBeNull()
  })

  it('Move to trash confirms with child count, deletes, refreshes tree, and returns to parent or space home', async () => {
    let deleted = false
    let treeCalls = 0
    let deleteCalls = 0
    as((url, init) => {
      if (url === '/api/spaces/eng/tree') {
        treeCalls += 1
        return json(200, {
          pages: deleted
            ? [{ id: 3, parent_id: null, title: 'Runbooks', slug: 'runbooks', position: 0 }]
            : [
                { id: 3, parent_id: null, title: 'Runbooks', slug: 'runbooks', position: 0 },
                { id: 7, parent_id: 3, title: 'Deploys', slug: 'deploys', position: 0 },
                { id: 9, parent_id: 7, title: 'Checklist', slug: 'checklist', position: 0 },
                { id: 10, parent_id: 9, title: 'Verify', slug: 'verify', position: 0 },
              ],
        })
      }
      if (url === '/api/spaces/eng/pages/7' && (!init?.method || init.method === 'GET')) {
        return json(200, { page: page() })
      }
      if (url === '/api/spaces/eng/pages/3') {
        return json(200, { page: page({ id: 3, parent_id: null, title: 'Runbooks', slug: 'runbooks', breadcrumbs: [] }) })
      }
      if (url === '/api/spaces/eng/pages/7' && init?.method === 'DELETE') {
        deleted = true
        deleteCalls += 1
        return json(200, { ok: true, id: 7, title: 'Deploys', child_count: 2 })
      }
    })

    render(App)
    await screen.findByRole('heading', { name: 'Deploys' })
    await waitFor(() => expect(treeCalls).toBe(1))

    await fireEvent.click(await screen.findByRole('button', { name: 'Move to trash' }))
    const dialog = await screen.findByRole('dialog', { name: 'Move to trash' })
    expect(within(dialog).getByText(/and 2 child pages to the trash/)).toBeTruthy()

    await fireEvent.click(within(dialog).getByRole('button', { name: 'Cancel' }))
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(deleteCalls).toBe(0)

    await fireEvent.click(screen.getByRole('button', { name: 'Move to trash' }))
    const dialog2 = await screen.findByRole('dialog', { name: 'Move to trash' })
    await fireEvent.click(within(dialog2).getByRole('button', { name: 'Move to trash' }))

    await waitFor(() => expect(deleteCalls).toBe(1))
    await waitFor(() => expect(treeCalls).toBe(2))
    await waitFor(() => expect(location.pathname).toBe('/s/eng/p/3-runbooks'))
    expect(await screen.findByRole('heading', { name: 'Runbooks' })).toBeTruthy()
  })

  it('Move to opens lazy MoveDialog, moves the page, refreshes the tree, and updates breadcrumbs', async () => {
    let moved = false
    let treeCalls = 0
    let movePayload = null
    as((url, init) => {
      if (url === '/api/spaces/eng/tree') {
        treeCalls += 1
        return json(200, {
          pages: moved
            ? [
                { id: 3, parent_id: null, title: 'Runbooks', slug: 'runbooks', position: 0 },
                { id: 8, parent_id: null, title: 'Platform', slug: 'platform', position: 1 },
                { id: 7, parent_id: 8, title: 'Deploys', slug: 'deploys', position: 0 },
              ]
            : [
                { id: 3, parent_id: null, title: 'Runbooks', slug: 'runbooks', position: 0 },
                { id: 7, parent_id: 3, title: 'Deploys', slug: 'deploys', position: 0 },
                { id: 8, parent_id: null, title: 'Platform', slug: 'platform', position: 1 },
              ],
        })
      }
      if (url === '/api/spaces/eng/pages/7') return json(200, { page: page() })
      if (url === '/api/spaces/eng/pages/7/move' && init?.method === 'POST') {
        moved = true
        movePayload = JSON.parse(init.body)
        return json(200, {
          page: page({
            parent_id: 8,
            breadcrumbs: [{ id: 8, title: 'Platform', slug: 'platform' }],
          }),
        })
      }
    })

    render(App)
    await screen.findByRole('heading', { name: 'Deploys' })
    const moveBtn = await screen.findByRole('button', { name: 'Move to' })
    moveBtn.focus()
    await fireEvent.click(moveBtn)

    const dialog = await screen.findByRole('dialog', { name: 'Move page' })
    expect(within(dialog).getByRole('radio', { name: 'Deploys' }).disabled).toBe(true)

    await fireEvent.click(within(dialog).getByRole('radio', { name: 'Platform' }))
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Move page' }))

    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())
    expect(movePayload).toEqual({ parent_id: 8, position: 0 })
    expect(treeCalls).toBe(2)

    const nav = screen.getByRole('navigation', { name: 'Breadcrumbs' })
    expect(within(nav).getByRole('link', { name: 'Platform' }).getAttribute('href')).toBe('/s/eng/p/8-platform')
    expect(within(nav).queryByRole('link', { name: 'Runbooks' })).toBeNull()
  })

  it('an old slug still opens the page and the URL is corrected', async () => {
    visit('/s/eng/p/7-old-name')
    as(() => json(200, { page: page() }))
    render(App)
    await screen.findByRole('heading', { name: 'Deploys' })
    await waitFor(() => expect(location.pathname).toBe('/s/eng/p/7-deploys'))
  })

  it('shows the not-found state for a 404', async () => {
    as(() => json(404, { code: 'not_found', message: 'x' }))
    render(App)
    expect(await screen.findByText(/doesn't exist, or you don't have access/)).toBeTruthy()
  })

  it('shows an error with Try again for a server failure', async () => {
    as(() => json(500, { code: 'internal', message: 'x' }))
    render(App)
    expect(await screen.findByRole('button', { name: 'Try again' })).toBeTruthy()
  })

  it('loads the page tree once per space visit, marks current page, and opens drawer', async () => {
    const treePages = [
      { id: 3, parent_id: null, title: 'Runbooks', slug: 'runbooks', position: 0 },
      { id: 7, parent_id: 3, title: 'Deploys', slug: 'deploys', position: 0 },
      { id: 8, parent_id: null, title: 'Overview', slug: 'overview', position: 1 },
    ]
    let treeCalls = 0
    as((url) => {
      if (url === '/api/spaces/eng/tree') {
        treeCalls += 1
        return json(200, { pages: treePages })
      }
      if (url === '/api/spaces/eng/pages/7') return json(200, { page: page() })
      if (url === '/api/spaces/eng/pages/8') {
        return json(200, {
          page: page({ id: 8, parent_id: null, title: 'Overview', slug: 'overview', breadcrumbs: [] }),
        })
      }
    })
    render(App)
    const tree = await screen.findByRole('tree', { name: 'Pages' })
    expect(within(tree).getByRole('link', { name: 'Deploys' }).getAttribute('aria-current')).toBe('page')
    expect(within(tree).getByRole('treeitem', { name: 'Runbooks' }).getAttribute('aria-expanded')).toBe('true')
    expect(treeCalls).toBe(1)

    // Navigating via drawer opens the page, closes the drawer, and reuses the cached tree.
    const pagesBtn = screen.getByRole('button', { name: /: pages and tickets$/ })
    await fireEvent.click(pagesBtn)
    const dialog = await screen.findByRole('dialog', { name: 'Pages' })
    await fireEvent.click(within(dialog).getByRole('treeitem', { name: 'Overview' }))

    expect(await screen.findByRole('heading', { name: 'Overview' })).toBeTruthy()
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(treeCalls).toBe(1)
  })

  it('shows the right rail with On this page and Linked from and jumps to anchors', async () => {
    as((url) => {
      if (url === '/api/spaces/eng/pages/7') {
        return json(200, {
          page: page({
            html: '<h2 id="rollback">Rollback</h2><p id="^s1">Undo step</p><p><a class="wikilink" href="/s/eng/p/8-notes#%5Eb2">Jump to Notes</a></p>',
            headings: [
              { level: 1, text: 'Deploys', id: 'deploys' },
              { level: 2, text: 'Rollback', id: 'rollback' },
            ],
            linked_from: [{ id: 8, space_key: 'eng', title: 'Notes', slug: 'notes' }],
          }),
        })
      }
      if (url === '/api/spaces/eng/pages/8') {
        return json(200, {
          page: page({
            id: 8,
            title: 'Notes',
            slug: 'notes',
            html: '<p id="^b2">Target block</p>',
            headings: [],
            linked_from: [],
          }),
        })
      }
    })

    const scrollSpy = vi.spyOn(Element.prototype, 'scrollIntoView').mockImplementation(() => {})
    try {
      render(App)
      const rail = await screen.findByRole('complementary', { name: 'Page navigation and backlinks' })
      const toc = within(rail).getByRole('navigation', { name: 'On this page' })
      expect(within(toc).getByRole('link', { name: 'Rollback' }).getAttribute('href')).toBe('#rollback')
      const backlinks = within(rail).getByRole('navigation', { name: 'Linked from' })
      expect(within(backlinks).getByRole('link', { name: 'Notes' }).getAttribute('href')).toBe('/s/eng/p/8-notes')

      // Clicking a resolved wiki link with a block fragment navigates and scrolls to the ^b2 element.
      await fireEvent.click(screen.getByRole('link', { name: 'Jump to Notes' }))
      await screen.findByRole('heading', { name: 'Notes' })
      await waitFor(() => expect(scrollSpy).toHaveBeenCalled())
      const scrolledEl = scrollSpy.mock.instances.at(-1)
      expect(scrolledEl?.id).toBe('^b2')
    } finally {
      scrollSpy.mockRestore()
    }
  })

  it('hides the right rail when headings and backlinks are empty', async () => {
    as((url) => url === '/api/spaces/eng/pages/7' && json(200, { page: page() }))
    render(App)
    await screen.findByRole('heading', { name: 'Deploys' })
    expect(screen.queryByRole('complementary', { name: 'Page navigation and backlinks' })).toBeNull()
  })

  it('links an unlinked mention, shows a toast, refreshes the rail, and handles 409 conflicts', async () => {
    let linked = false
    let conflictMode = false
    let linkPayload = null
    as((url, init) => {
      if (url === '/api/spaces/eng/pages/7') {
        return json(200, {
          page: page({
            linked_from: linked ? [{ id: 12, space_key: 'eng', title: 'Checklist', slug: 'checklist' }] : [],
            mentioned_in: linked ? [] : [{ id: 12, space_key: 'eng', title: 'Checklist', slug: 'checklist' }],
          }),
        })
      }
      if (url === '/api/spaces/eng/pages/12' && (!init?.method || init.method === 'GET')) {
        return json(200, { page: page({ id: 12, title: 'Checklist', slug: 'checklist', version: 3 }) })
      }
      if (url === '/api/spaces/eng/pages/12/link-mention' && init?.method === 'POST') {
        linkPayload = JSON.parse(init.body)
        if (conflictMode) {
          return json(409, { code: 'conflict', message: 'conflict', current: 4 })
        }
        linked = true
        return json(200, { page: page({ id: 12, title: 'Checklist', slug: 'checklist', version: 4 }) })
      }
    })

    render(App)
    const rail = await screen.findByRole('complementary', { name: 'Page navigation and backlinks' })
    const mentioned = within(rail).getByRole('navigation', { name: 'Mentioned in' })
    expect(within(mentioned).getByRole('link', { name: 'Checklist' }).getAttribute('href')).toBe('/s/eng/p/12-checklist')

    // Conflict first: shows toast asking to reload and keeps row in Mentioned in.
    conflictMode = true
    await fireEvent.click(within(mentioned).getByRole('button', { name: 'Link it' }))
    expect(await screen.findByText(/Reload and try again/)).toBeTruthy()
    expect(linkPayload).toEqual({ target_id: 7, base_version: 3 })

    // Success: shows toast and refreshes rail (moves from Mentioned in to Linked from).
    conflictMode = false
    await fireEvent.click(within(mentioned).getByRole('button', { name: 'Link it' }))
    expect(await screen.findByText('Linked in Checklist')).toBeTruthy()
    const backlinks = await within(rail).findByRole('navigation', { name: 'Linked from' })
    expect(within(backlinks).getByRole('link', { name: 'Checklist' })).toBeTruthy()
    expect(within(rail).queryByRole('navigation', { name: 'Mentioned in' })).toBeNull()
  })

  it('shows an error alert in Mentioned in when linking fails and hides Link it for viewers', async () => {
    as((url, init) => {
      if (url === '/api/spaces/eng/pages/7') {
        return json(200, {
          page: page({
            role: 'viewer',
            mentioned_in: [{ id: 12, space_key: 'eng', title: 'Checklist', slug: 'checklist' }],
          }),
        })
      }
      if (url === '/api/spaces/eng/pages/12' && (!init?.method || init.method === 'GET')) {
        return json(200, { page: page({ id: 12, title: 'Checklist', slug: 'checklist', version: 1 }) })
      }
      if (url === '/api/spaces/eng/pages/12/link-mention' && init?.method === 'POST') {
        return json(403, { code: 'forbidden', message: 'Your role in this space does not allow that.' })
      }
    })

    const { unmount } = render(App)
    const viewerRail = await screen.findByRole('complementary', { name: 'Page navigation and backlinks' })
    expect(within(viewerRail).getByRole('navigation', { name: 'Mentioned in' })).toBeTruthy()
    expect(within(viewerRail).queryByRole('button', { name: 'Link it' })).toBeNull()
    unmount()

    as((url, init) => {
      if (url === '/api/spaces/eng/pages/7') {
        return json(200, {
          page: page({
            role: 'editor',
            mentioned_in: [{ id: 12, space_key: 'eng', title: 'Checklist', slug: 'checklist' }],
          }),
        })
      }
      if (url === '/api/spaces/eng/pages/12' && (!init?.method || init.method === 'GET')) {
        return json(200, { page: page({ id: 12, title: 'Checklist', slug: 'checklist', version: 1 }) })
      }
      if (url === '/api/spaces/eng/pages/12/link-mention' && init?.method === 'POST') {
        return json(403, { code: 'forbidden', message: 'Your role in this space does not allow that.' })
      }
    })

    render(App)
    const rail = await screen.findByRole('complementary', { name: 'Page navigation and backlinks' })
    const mentioned = within(rail).getByRole('navigation', { name: 'Mentioned in' })
    await fireEvent.click(within(mentioned).getByRole('button', { name: 'Link it' }))
    expect((await within(mentioned).findByRole('alert')).textContent).toContain("don't have permission")
  })

  it('hides Attachments section for viewers and editors when empty, and hides Attach file and drop look for viewers', async () => {
    as(() => json(200, { page: page({ role: 'viewer', attachments: [] }) }))
    const { unmount } = render(App)
    await screen.findByRole('heading', { name: 'Deploys' })
    expect(screen.queryByRole('heading', { name: /Attachments/ })).toBeNull()
    expect(screen.queryByRole('button', { name: 'Attach file' })).toBeNull()

    await fireEvent.dragEnter(window, { dataTransfer: { types: ['Files'], files: [new File(['x'], 'a.txt')] } })
    expect(screen.queryByText(/Drop to attach to/)).toBeNull()
    unmount()
  })

  it('shows the key mark on a file an agent uploaded', async () => {
    const file = {
      id: 22, filename: 'plan.pdf', mime: 'application/pdf', size: 4096, url: '/files/def/plan.pdf',
      uploaded_by: { id: 3, username: 'rina', display_name: 'Rina' }, via: 'Claude Code', created_at: 1,
    }
    as(() => json(200, { page: page({ role: 'viewer', attachments: [file] }) }))
    const { unmount } = render(App)
    await screen.findByRole('link', { name: 'plan.pdf' })
    expect(await screen.findByLabelText("Made by Claude Code with Rina's API key.")).toBeTruthy()
    unmount()
  })

  it('lets space admins inspect trashed files (?trashed=true) and restore from toast, while editors do not fetch trashed', async () => {
    const now = Math.floor(Date.now() / 1000)
    const file = {
      id: 21,
      filename: 'diagram.png',
      mime: 'image/png',
      size: 2048,
      url: '/files/abc/diagram.png',
      uploaded_by: { id: 2, username: 'bob', display_name: 'Bob' },
      via: null,
      created_at: now - 100,
    }
    let trashedRequests = 0
    let trashedList = []

    as((url, init) => {
      if (url === '/api/spaces/eng/pages/7') {
        return json(200, { page: page({ role: 'editor', attachments: [file] }) })
      }
      if (url === '/api/spaces/eng/pages/7/attachments?trashed=true') {
        trashedRequests += 1
        return json(200, { attachments: trashedList })
      }
      if (url === '/api/spaces/eng/pages/7/attachments/21' && init?.method === 'DELETE') {
        trashedList = [{ ...file, deleted_at: now }]
        return json(200, { ok: true, id: 21, filename: 'diagram.png' })
      }
    })

    const { unmount } = render(App)
    const trashBtn = await screen.findByRole('button', { name: 'Move diagram.png to trash' })
    expect(screen.queryByRole('button', { name: 'Show trashed files' })).toBeNull()
    expect(trashedRequests).toBe(0)

    await fireEvent.click(trashBtn)
    const strip = screen.getByRole('group', { name: /Move diagram\.png to the trash\?/ })
    await fireEvent.click(within(strip).getByRole('button', { name: 'Move to trash' }))
    expect(await screen.findByText('Moved diagram.png to the trash.')).toBeTruthy()
    expect(screen.queryByRole('button', { name: 'Restore' })).toBeNull()
    unmount()

    clearToasts()
    trashedList = [{ ...file, deleted_at: now }]
    as((url, init) => {
      if (url === '/api/spaces/eng/pages/7') {
        return json(200, { page: page({ role: 'admin', attachments: [] }) })
      }
      if (url === '/api/spaces/eng/pages/7/attachments?trashed=true') {
        trashedRequests += 1
        return json(200, { attachments: trashedList })
      }
      if (url === '/api/spaces/eng/pages/7/attachments/21/restore' && init?.method === 'POST') {
        trashedList = []
        return json(200, file)
      }
    })

    render(App)
    expect(await screen.findByText('No files on this page.')).toBeTruthy()
    expect(trashedRequests).toBe(0)
    await fireEvent.click(screen.getByRole('button', { name: 'Show trashed files' }))
    expect(await screen.findByText('diagram.png', { selector: '.name' })).toBeTruthy()
    expect(trashedRequests).toBe(1)

    await fireEvent.click(screen.getByRole('button', { name: /Restore diagram\.png/ }))
    expect(await screen.findByText('Restored diagram.png. Links to it work again.')).toBeTruthy()
    expect(screen.getByRole('link', { name: 'diagram.png' })).toBeTruthy()
  })
})

describe('Missing wiki link on the page view', () => {
  const html = '<p>Go to <span class="wikilink wikilink-missing" data-title="Release plan">Release plan</span>.</p>'
  beforeEach(() => {
    clearTreeCache()
    clearToasts()
    visit('/s/eng/p/7-deploys')
  })

  it('editors get a link that opens New page with the title filled in', async () => {
    as((url) => url === '/api/spaces/eng/pages/7' && json(200, { page: page({ html, role: 'editor' }) }))
    render(App)
    const link = await screen.findByRole('link', { name: 'Release plan' })
    expect(link.getAttribute('href')).toBe('/s/eng/new?title=Release%20plan')
    expect(link.classList.contains('wikilink-missing')).toBe(true)
  })

  it('viewers get plain text', async () => {
    as((url) => url === '/api/spaces/eng/pages/7' && json(200, { page: page({ html, role: 'viewer' }) }))
    render(App)
    expect(await screen.findByText('Release plan')).toBeTruthy()
    expect(screen.queryByRole('link', { name: 'Release plan' })).toBeNull()
  })
})

describe('New page', () => {
  const space = (role) => ({ key: 'eng', name: 'Engineering', description: '', role })
  beforeEach(() => clearTreeCache())
  // The rich editor loads in its own chunk after the form; the create button waits for it.
  const editorSurface = () =>
    waitFor(
      () => {
        const el = document.querySelector('.ProseMirror')
        if (!el?.editor) throw new Error('editor not mounted')
        return el
      },
      { timeout: 15000 },
    )

  it('uses the rich editor, with the callout and diagram buttons, not a Markdown box', async () => {
    visit('/s/eng/new')
    as((url) => url === '/api/spaces/eng' && json(200, { space: space('editor') }))
    render(App)
    await editorSurface()
    expect(screen.getByRole('toolbar', { name: 'Formatting' })).toBeTruthy()
    expect(screen.getByRole('button', { name: 'Insert callout' })).toBeTruthy()
    expect(screen.getByRole('button', { name: 'Insert diagram' })).toBeTruthy()
    expect(screen.queryByRole('textbox', { name: 'Content (Markdown)' })).toBeNull()
  })

  it('prefills the title from ?title= (a missing [[link]] leads here)', async () => {
    visit('/s/eng/new?title=Release%20notes')
    as((url) => url === '/api/spaces/eng' && json(200, { space: space('editor') }))
    render(App)
    expect((await screen.findByRole('textbox', { name: 'Title' })).value).toBe('Release notes')
  })

  it('creates a page whose body was built with the toolbar', async () => {
    visit('/s/eng/new')
    let posted
    as((url, init) => {
      if (url === '/api/spaces/eng') return json(200, { space: space('editor') })
      if (url === '/api/spaces/eng/pages' && init?.method === 'POST') {
        posted = JSON.parse(init.body)
        return json(500, { code: 'internal', message: 'x' })
      }
    })
    render(App)
    await editorSurface()
    await fireEvent.input(await screen.findByRole('textbox', { name: 'Title' }), { target: { value: 'Diagram page' } })
    await fireEvent.click(screen.getByRole('button', { name: 'Insert diagram' }))
    await fireEvent.click(screen.getByRole('button', { name: 'Create page' }))
    await screen.findByText('Page not created.')
    expect(posted.markdown).toMatch(/^```mermaid\nflowchart LR/)
  })

  it('viewers see no form', async () => {
    visit('/s/eng/new')
    as((url) => url === '/api/spaces/eng' && json(200, { space: space('viewer') }))
    render(App)
    expect(await screen.findByText("You can't create pages here")).toBeTruthy()
    expect(screen.queryByRole('textbox', { name: 'Title' })).toBeNull()
  })

  it('requires a title, then creates and goes to the page', async () => {
    visit('/s/eng/new')
    let posted
    as((url, init) => {
      if (url === '/api/spaces/eng') return json(200, { space: space('editor') })
      if (url === '/api/spaces/eng/pages' && init?.method === 'POST') {
        posted = JSON.parse(init.body)
        return json(201, { page: page({ id: 9, title: 'Fresh', slug: 'fresh', parent_id: null, breadcrumbs: [] }) })
      }
      if (url === '/api/spaces/eng/pages/9') return json(200, { page: page({ id: 9, title: 'Fresh', slug: 'fresh', version: 1, breadcrumbs: [] }) })
    })
    render(App)
    const title = await screen.findByRole('textbox', { name: 'Title' })
    const surface = await editorSurface()
    await fireEvent.click(screen.getByRole('button', { name: 'Create page' }))
    expect(await screen.findByText('Enter a title for the page.')).toBeTruthy()
    await fireEvent.input(title, { target: { value: 'Fresh' } })
    surface.editor.commands.setContent('# hi', { contentType: 'markdown' })
    await fireEvent.click(screen.getByRole('button', { name: 'Create page' }))
    expect(await screen.findByRole('heading', { name: 'Fresh' })).toBeTruthy()
    expect(posted).toEqual({ title: 'Fresh', markdown: '# hi', parent_id: null })
    expect(location.pathname).toBe('/s/eng/p/9-fresh')
    expect(screen.getByText('Created by Alice')).toBeTruthy()
  })

  it('creates under the parent given in the query', async () => {
    visit('/s/eng/new?parent=7')
    let posted
    as((url, init) => {
      if (url === '/api/spaces/eng') return json(200, { space: space('editor') })
      if (url === '/api/spaces/eng/pages/7') return json(200, { page: page() })
      if (url === '/api/spaces/eng/pages' && init?.method === 'POST') {
        posted = JSON.parse(init.body)
        return json(500, { code: 'internal', message: 'x' })
      }
    })
    render(App)
    expect(await screen.findByText('Under Deploys')).toBeTruthy()
    await editorSurface()
    await fireEvent.input(screen.getByRole('textbox', { name: 'Title' }), { target: { value: 'Child' } })
    await fireEvent.click(screen.getByRole('button', { name: 'Create page' }))
    expect(await screen.findByText('Page not created.')).toBeTruthy()
    expect(posted.parent_id).toBe(7)
  })

  it('shows the sidebar tree on NewPage and refreshes it after creating a page', async () => {
    visit('/s/eng/new')
    let created = false
    let treeCalls = 0
    as((url, init) => {
      if (url === '/api/spaces/eng') return json(200, { space: space('editor') })
      if (url === '/api/spaces/eng/tree') {
        treeCalls += 1
        return json(200, {
          pages: created
            ? [
                { id: 1, parent_id: null, title: 'Old', slug: 'old', position: 0 },
                { id: 9, parent_id: null, title: 'Fresh', slug: 'fresh', position: 1 },
              ]
            : [{ id: 1, parent_id: null, title: 'Old', slug: 'old', position: 0 }],
        })
      }
      if (url === '/api/spaces/eng/pages' && init?.method === 'POST') {
        created = true
        return json(201, { page: page({ id: 9, title: 'Fresh', slug: 'fresh', parent_id: null, breadcrumbs: [] }) })
      }
      if (url === '/api/spaces/eng/pages/9') {
        return json(200, { page: page({ id: 9, title: 'Fresh', slug: 'fresh', version: 1, breadcrumbs: [] }) })
      }
    })
    render(App)
    const tree = await screen.findByRole('tree', { name: 'Pages' })
    expect(within(tree).getByRole('treeitem', { name: 'Old' })).toBeTruthy()
    expect(treeCalls).toBe(1)

    await editorSurface()
    await fireEvent.input(screen.getByRole('textbox', { name: 'Title' }), { target: { value: 'Fresh' } })
    await fireEvent.click(screen.getByRole('button', { name: 'Create page' }))

    expect(await screen.findByRole('heading', { name: 'Fresh' })).toBeTruthy()
    const updatedTree = await screen.findByRole('tree', { name: 'Pages' })
    expect(within(updatedTree).getByRole('link', { name: 'Fresh' }).getAttribute('aria-current')).toBe('page')
    expect(treeCalls).toBe(2)
  })
})

describe('Watch button on the page view', () => {
  beforeEach(() => {
    clearTreeCache()
    clearToasts()
    visit('/s/eng/p/7-deploys')
  })

  it('watches with PUT, toasts, and updates the Watchers line; unwatches with DELETE', async () => {
    const calls = []
    as((url, init) => {
      if (url === '/api/spaces/eng/pages/7/watch') {
        calls.push(init.method)
        return new Response(null, { status: 204 })
      }
      return json(200, { page: page({ watching: false, watchers: { count: 2, you: false } }) })
    })
    render(App)
    const btn = await screen.findByRole('button', { name: 'Watch' })
    expect(btn.getAttribute('aria-pressed')).toBe('false')
    await fireEvent.click(btn)
    expect(await screen.findByText("Watching. You'll get a notification when someone else edits or comments.")).toBeTruthy()
    await waitFor(() => expect(screen.getByRole('button', { name: 'Watching' }).getAttribute('aria-pressed')).toBe('true'))
    expect(calls).toEqual(['PUT'])
    await fireEvent.click(screen.getByRole('button', { name: 'Watching' }))
    expect(await screen.findByText("Stopped watching. You won't get notifications for this page.")).toBeTruthy()
    expect(calls).toEqual(['PUT', 'DELETE'])
    await waitFor(() => expect(screen.getByRole('button', { name: 'Watch' }).getAttribute('aria-pressed')).toBe('false'))
  })

  it('shows "You and 2 others" in the rail when watching', async () => {
    as(() => json(200, { page: page({ watching: true, watchers: { count: 3, you: true } }) }))
    render(App)
    expect(await screen.findByText('You and 2 others')).toBeTruthy()
  })

  it('keeps the old state and toasts the failure', async () => {
    as((url) => {
      if (url === '/api/spaces/eng/pages/7/watch') return json(500, { code: 'x', message: 'x' })
      return json(200, { page: page({ watching: false, watchers: { count: 0, you: false } }) })
    })
    render(App)
    await fireEvent.click(await screen.findByRole('button', { name: 'Watch' }))
    expect(await screen.findByText("Couldn't change watching. Check your connection and try again.")).toBeTruthy()
    expect(screen.getByRole('button', { name: 'Watch' }).getAttribute('aria-pressed')).toBe('false')
  })
})
