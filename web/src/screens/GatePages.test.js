// Gate sweep, pages / Home / shared header (TRIB-105): one test or more per finding.
import { describe, it, expect, beforeEach, vi } from 'vitest'
import { render, screen, fireEvent, waitFor, within } from '@testing-library/svelte'
import { readFileSync } from 'node:fs'
import App from '../App.svelte'
import { route } from '../app/router.svelte.js'
import { session } from '../app/session.svelte.js'
import { clearTreeCache } from '../app/spaceTree.svelte.js'
import { toasts, clearToasts } from '../ui/toast.svelte.js'

const json = (status, body) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })
const user = { id: 2, username: 'bob', display_name: 'Bob', is_site_admin: false }
const space = { key: 'eng', name: 'Engineering', description: '', role: 'editor' }
const at = Math.floor(Date.now() / 1000) - 60

const page = (over = {}) => ({
  id: 7, space_key: 'eng', parent_id: null, title: 'Deploys', slug: 'deploys', version: 4, markdown: 'Hello\n',
  html: '<p>Hello</p>', role: 'editor', breadcrumbs: [], headings: [], linked_from: [], mentioned_in: [],
  updated_by: 'Alice', updated_via: null, updated_at: at, ...over,
})

function visit(path) {
  history.replaceState(null, '', path)
  route.path = location.pathname
  route.search = location.search
  route.hash = ''
}

function as(handler) {
  session.status = 'in'
  session.user = user
  globalThis.fetch = vi.fn(async (url, init) => (url === '/api/me' ? json(200, { user }) : handler(url, init)) || json(404, { code: 'not_found', message: 'x' }))
}

const editorReady = () => waitFor(() => expect(document.querySelector('.ProseMirror')?.editor).toBeTruthy(), { timeout: 15000 })

beforeEach(() => {
  localStorage.clear()
  document.body.replaceChildren()
  clearTreeCache()
  clearToasts()
  Element.prototype.scrollIntoView = vi.fn()
})

describe('F6: saving says so', () => {
  it('Save page shows "Saved as v5."', { timeout: 60000 }, async () => {
    visit('/s/eng/p/7-deploys/edit')
    as((url, init) => url === '/api/spaces/eng/pages/7' && json(200, { page: page(init?.method === 'PUT' ? { version: 5 } : {}) }))
    render(App)
    await editorReady()
    await fireEvent.click(screen.getByRole('button', { name: 'Save page' }))
    await waitFor(() => expect(toasts.map((t) => t.message)).toEqual(['Saved as v5.']))
    expect(location.pathname).toBe('/s/eng/p/7-deploys')
  })

  it('Create page shows "Created <title>."', { timeout: 60000 }, async () => {
    visit('/s/eng/new')
    as((url, init) => {
      if (url === '/api/spaces/eng') return json(200, { space })
      if (url === '/api/spaces/eng/pages' && init?.method === 'POST') return json(200, { page: page({ id: 9, title: 'Rollbacks', slug: 'rollbacks' }) })
    })
    render(App)
    await editorReady()
    await fireEvent.input(screen.getByRole('textbox', { name: 'Title' }), { target: { value: 'Rollbacks' } })
    await fireEvent.click(screen.getByRole('button', { name: 'Create page' }))
    await waitFor(() => expect(toasts.map((t) => t.message)).toEqual(['Created Rollbacks.']))
  })
})

describe('F4: focus after a change', () => {
  it('Show older changes focuses the first newly shown row', async () => {
    visit('/')
    const change = (id) => ({ page_id: id, slug: `p${id}`, title: `Page ${id}`, space_key: 'eng', space_name: 'Engineering', version: 2, at: at - id, actor: `p${id}`, via: null, summary: '' })
    as((url) => {
      if (url === '/api/spaces') return json(200, { spaces: [space] })
      if (url === '/api/recent') return json(200, { changes: [change(1)], next_cursor: 'n' })
      if (url === '/api/recent?cursor=n') return json(200, { changes: [change(2), change(3)], next_cursor: null })
    })
    render(App)
    const more = await screen.findByRole('button', { name: 'Show older changes' })
    more.focus()
    await fireEvent.click(more)
    await waitFor(() => expect(document.activeElement).toBe(screen.getByRole('link', { name: 'Page 2' })))
  })

  it("choosing a page in the phone drawer focuses the new page's heading", async () => {
    visit('/s/eng/p/7-deploys')
    as((url) => {
      if (url === '/api/spaces/eng') return json(200, { space })
      if (url === '/api/spaces/eng/tree') return json(200, { pages: [{ id: 7, parent_id: null, title: 'Deploys', slug: 'deploys', position: 0 }, { id: 8, parent_id: null, title: 'Runbooks', slug: 'runbooks', position: 1 }] })
      if (url === '/api/spaces/eng/pages/7') return json(200, { page: page() })
      if (url === '/api/spaces/eng/pages/8') return json(200, { page: page({ id: 8, title: 'Runbooks', slug: 'runbooks' }) })
      if (url.endsWith('/comments')) return json(200, { comments: [] })
    })
    render(App)
    await screen.findByRole('heading', { level: 1, name: 'Deploys' })
    await fireEvent.click(await screen.findByRole('button', { name: /Engineering/, expanded: false }))
    const drawer = await screen.findByRole('dialog')
    await fireEvent.click(within(drawer).getByRole('treeitem', { name: 'Runbooks' }).querySelector('a') ?? within(drawer).getByText('Runbooks'))
    await waitFor(() => expect(document.activeElement).toBe(screen.getByRole('heading', { level: 1, name: 'Runbooks' })), { timeout: 5000 })
  })
})

describe('F27, F29: Diff sidebar and missing things', () => {
  it('Diff has the page tree, as History does', async () => {
    visit('/s/eng/p/7-deploys/diff')
    as((url) => {
      if (url === '/api/spaces/eng') return json(200, { space })
      if (url === '/api/spaces/eng/tree') return json(200, { pages: [] })
      if (url === '/api/spaces/eng/pages/7') return json(200, { page: page() })
      if (url === '/api/spaces/eng/pages/7/diff') return json(200, { from: { version: 3 }, to: { version: 4 }, blocks: [] })
    })
    render(App)
    expect(await screen.findByRole('complementary', { name: 'Pages' })).toBeTruthy()
  })

  it('a missing page sets the not-found tab title', async () => {
    visit('/s/eng/p/99-gone')
    as((url) => url === '/api/spaces/eng' && json(200, { space }))
    render(App)
    await screen.findByText("This page doesn't exist, or you don't have access to it.", {}, { timeout: 15000 })
    await waitFor(() => expect(document.title).toBe('Page not found · Tributary'))
  })

  it('a missing space is asked for once', async () => {
    visit('/s/nope')
    as(() => undefined)
    render(App)
    await screen.findByRole('link', { name: /Home/ })
    await new Promise((r) => setTimeout(r, 50))
    expect(fetch.mock.calls.filter(([url]) => url === '/api/spaces/nope')).toHaveLength(1)
  })
})

describe('F10, F14, F34: touch sizes and the phone edge (CSS)', () => {
  const css = (file) => readFileSync(`src/${file}`, 'utf8') // vitest runs from web/

  it.each(['parts/Header', 'parts/Breadcrumbs', 'parts/TicketKey', 'parts/SearchResult'])('%s has a 44 px tap area on touch', (file) => {
    expect(css(`${file}.svelte`)).toMatch(/@media \(pointer: coarse\)[\s\S]*::after[\s\S]*var\(--touch-target\)/)
  })

  it('tabs and comment actions are at least 44 px wide on touch', () => {
    expect(css('ui/Tabs.svelte')).toMatch(/@media \(pointer: coarse\)[\s\S]*min-width: var\(--touch-target\)/)
    expect(css('parts/CommentItem.svelte')).toMatch(/@media \(pointer: coarse\)[\s\S]*min-width: var\(--touch-target\)/)
  })

  it('Home space rows have no fixed width, and no pull or side padding on the phone', () => {
    const list = css('parts/SpaceList.svelte')
    expect(list).not.toContain('max-width: calc')
    expect(list).toMatch(/@media \(max-width: 639px\)[\s\S]*margin: 0;[\s\S]*--row-pad-x: var\(--s-0\)/)
  })

})
