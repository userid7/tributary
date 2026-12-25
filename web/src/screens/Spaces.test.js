import { describe, it, expect, beforeEach, vi } from 'vitest'
import { render, screen, fireEvent, waitFor, within } from '@testing-library/svelte'
import App from '../App.svelte'
import { route } from '../app/router.svelte.js'
import { session } from '../app/session.svelte.js'
import { clearTreeCache } from '../app/spaceTree.svelte.js'

const json = (status, body) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })
const admin = { id: 1, username: 'alice', display_name: 'Alice', is_site_admin: true }
const member = { id: 2, username: 'bob', display_name: 'Bob', is_site_admin: false }

function visit(path) {
  history.replaceState(null, '', path)
  route.path = location.pathname
}

function as(user, handler) {
  session.status = 'in'
  session.user = user
  globalThis.fetch = vi.fn(async (url, init) => handler(url, init) ?? json(404, { code: 'not_found', message: 'x' }))
}

const spaces = [
  { key: 'eng', name: 'Engineering', description: '', role: 'admin' },
  { key: 'ops', name: 'Operations', description: '', role: 'viewer' },
]

describe('Home', () => {
  beforeEach(() => visit('/'))

  it('lists the visible spaces with name and your role as links, without the key', async () => {
    as(member, (url) => url === '/api/spaces' && json(200, { spaces }))
    render(App)
    const list = await screen.findByRole('list', { name: 'Your spaces' })
    const rows = within(list).getAllByRole('link')
    expect(rows.map((r) => r.getAttribute('href'))).toEqual(['/s/eng', '/s/ops'])
    expect(rows[0].textContent).toContain('Engineering')
    expect(rows[0].textContent).not.toContain('eng')
    expect(rows[0].textContent).toContain('Admin')
    expect(rows[1].textContent).toContain('Viewer')
    expect(screen.queryByRole('button', { name: 'Create space' })).toBeNull()
  })

  it('offers a site admin a secondary Create space next to a non-empty list', async () => {
    as(admin, (url) => url === '/api/spaces' && json(200, { spaces }))
    render(App)
    await screen.findByRole('list', { name: 'Your spaces' })
    expect(screen.getByRole('button', { name: 'Create space' })).toBeTruthy()
  })

  it('empty site, site admin: Create the first space opens the dialog', async () => {
    as(admin, (url) => url === '/api/spaces' && json(200, { spaces: [] }))
    render(App)
    const btn = await screen.findByRole('button', { name: 'Create the first space' })
    expect(screen.queryByText(/Ask a site admin for access/)).toBeNull()
    await fireEvent.click(btn)
    expect(await screen.findByRole('dialog', { name: 'Create a space' })).toBeTruthy()
  })

  it('empty site, everyone else: Ask a site admin for access, and no create control', async () => {
    as(member, (url) => url === '/api/spaces' && json(200, { spaces: [] }))
    render(App)
    expect(await screen.findByText('Ask a site admin for access.')).toBeTruthy()
    expect(screen.queryByRole('button', { name: /Create/ })).toBeNull()
    expect(screen.queryByRole('dialog')).toBeNull()
  })

  it('shows the loading rows after 300 ms, then an error with Try again that reloads', async () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
    let calls = 0
    as(member, (url) => {
      if (url !== '/api/spaces') return
      calls++
      return calls === 1 ? new Promise(() => {}) : json(200, { spaces })
    })
    render(App)
    expect(screen.queryByText('Loading your spaces…')).toBeNull()
    await vi.advanceTimersByTimeAsync(300)
    expect(screen.getByText('Loading your spaces…')).toBeTruthy()
    vi.useRealTimers()

    as(member, (url) => url === '/api/spaces' && json(500, { code: 'storage', message: 'x' }))
    visit('/')
    const { unmount } = render(App)
    expect(await screen.findByText(/Couldn't load your spaces/)).toBeTruthy()
    expect(screen.getByRole('alert')).toBeTruthy()
    globalThis.fetch = vi.fn(async () => json(200, { spaces }))
    await fireEvent.click(screen.getByRole('button', { name: 'Try again' }))
    expect(await screen.findByRole('list', { name: 'Your spaces' })).toBeTruthy()
    unmount()
  })
})

describe('Create space', () => {
  beforeEach(() => visit('/'))

  async function open() {
    render(App)
    await fireEvent.click(await screen.findByRole('button', { name: 'Create the first space' }))
    await screen.findByRole('dialog')
  }

  it('suggests the key from the name, validates each key rule, and does not call the API when invalid', async () => {
    as(admin, (url) => url === '/api/spaces' && json(200, { spaces: [] }))
    await open()
    await fireEvent.input(screen.getByLabelText('Name'), { target: { value: 'Platform Team' } })
    expect(screen.getByLabelText('Key').value).toBe('platform-team')

    const submit = () => fireEvent.click(screen.getByRole('button', { name: 'Create space' }))
    for (const [key, message] of [
      ['a', 'The key must be 2 to 32 characters long.'],
      ['a'.repeat(33), 'The key must be 2 to 32 characters long.'],
      ['Eng', 'The key can only use lowercase letters, numbers and dashes.'],
      ['e g', 'The key can only use lowercase letters, numbers and dashes.'],
    ]) {
      await fireEvent.input(screen.getByLabelText('Key'), { target: { value: key } })
      await submit()
      expect(screen.getByText(message)).toBeTruthy()
    }
    await fireEvent.input(screen.getByLabelText('Name'), { target: { value: '  ' } })
    await submit()
    expect(screen.getByText('Enter a name for the space.')).toBeTruthy()
    expect(globalThis.fetch.mock.calls.filter(([, i]) => i?.method === 'POST')).toHaveLength(0)
  })

  it('creates the space and goes to it', async () => {
    as(admin, (url, init) => {
      if (url === '/api/spaces' && init.method === 'POST') return json(201, { space: { ...spaces[0], key: 'platform' } })
      if (url === '/api/spaces') return json(200, { spaces: [] })
      if (url === '/api/spaces/platform') return json(200, { space: { ...spaces[0], name: 'Platform', key: 'platform' } })
    })
    await open()
    await fireEvent.input(screen.getByLabelText('Name'), { target: { value: 'Platform' } })
    await fireEvent.click(screen.getByRole('button', { name: 'Create space' }))
    await waitFor(() => expect(location.pathname).toBe('/s/platform'))
    const post = globalThis.fetch.mock.calls.find(([, i]) => i?.method === 'POST')
    expect(JSON.parse(post[1].body)).toEqual({ key: 'platform', name: 'Platform' })
    expect(await screen.findByRole('heading', { name: 'Platform' })).toBeTruthy()
  })

  it('shows the server message for a duplicate key under the Key field and keeps the choices', async () => {
    as(admin, (url, init) => {
      if (url === '/api/spaces' && init.method === 'POST')
        return json(422, { code: 'invalid', message: 'That key is already taken. Choose another.' })
      if (url === '/api/spaces') return json(200, { spaces: [] })
    })
    await open()
    await fireEvent.input(screen.getByLabelText('Name'), { target: { value: 'Engineering' } })
    await fireEvent.click(screen.getByRole('button', { name: 'Create space' }))
    const msg = await screen.findByText('That key is already taken. Choose another.')
    expect(screen.getByLabelText('Key').getAttribute('aria-describedby')).toContain(msg.id)
    expect(screen.getByLabelText('Name').value).toBe('Engineering')
  })

  it('shows a form alert when the server cannot be reached', async () => {
    as(admin, (url, init) => {
      if (url === '/api/spaces' && init.method === 'POST') throw new Error('offline')
      if (url === '/api/spaces') return json(200, { spaces: [] })
    })
    await open()
    await fireEvent.input(screen.getByLabelText('Name'), { target: { value: 'Engineering' } })
    await fireEvent.click(screen.getByRole('button', { name: 'Create space' }))
    expect(await screen.findByText('Space not created.')).toBeTruthy()
  })
})

describe('Space home', () => {
  const view = (role, description = '') => ({ key: 'eng', name: 'Engineering', description, role })
  beforeEach(() => {
    clearTreeCache()
    visit('/s/eng')
  })

  it('editors see the empty state with a Create the first page link', async () => {
    as(member, (url) => {
      if (url === '/api/spaces/eng') return json(200, { space: view('editor', 'How we build.') })
      if (url === '/api/recent?space=eng&limit=10') return json(200, { changes: [], next_cursor: null })
    })
    render(App)
    expect(await screen.findByRole('heading', { name: 'Engineering' })).toBeTruthy()
    expect(screen.getByText('How we build.')).toBeTruthy()
    expect(screen.getByText('This space has no pages yet.')).toBeTruthy()
    expect(screen.getByRole('link', { name: 'Create the first page' }).getAttribute('href')).toBe('/s/eng/new')
    expect(screen.queryByText('Coming soon')).toBeNull()
    expect(screen.getByRole('heading', { name: 'Recent changes in Engineering' })).toBeTruthy()
    expect(await screen.findByText('No changes yet')).toBeTruthy()
    expect(screen.queryByText(/Open a space to create/)).toBeNull()
  })

  it('lists the space\'s recent changes without repeating the space name, and Try again after an error', async () => {
    const change = { page_id: 5, slug: 'deploy', title: 'Deploy guide', space_key: 'eng', space_name: 'Engineering', version: 2, actor: 'Alice', via: null, at: Math.floor(Date.now() / 1000), summary: 'Add rollback' }
    let n = 0
    as(member, (url) => {
      if (url === '/api/spaces/eng') return json(200, { space: view('editor') })
      if (url === '/api/recent?space=eng&limit=10') return n++ === 0 ? json(500, { code: 'storage', message: 'x' }) : json(200, { changes: [change], next_cursor: null })
    })
    render(App)
    expect(await screen.findByText("Couldn't load recent changes.")).toBeTruthy()
    await fireEvent.click(screen.getByRole('button', { name: 'Try again' }))
    const link = await screen.findByRole('link', { name: 'Deploy guide' })
    expect(link.getAttribute('href')).toBe('/s/eng/p/5-deploy')
    expect(screen.queryByText('in Engineering')).toBeNull()
  })

  it('a space admin with tickets off gets Turn on tickets; editors and spaces with tickets on do not', async () => {
    const answer = (role, tickets_enabled) => (url) => url === '/api/spaces/eng' && json(200, { space: { ...view(role), tickets_enabled } })
    as(member, answer('admin', false))
    const first = render(App)
    expect(await screen.findByRole('button', { name: 'Turn on tickets' })).toBeTruthy()
    first.unmount()

    as(member, answer('editor', false))
    const second = render(App)
    await screen.findByRole('heading', { name: 'Engineering' })
    expect(screen.queryByRole('button', { name: 'Turn on tickets' })).toBeNull()
    second.unmount()

    as(member, answer('admin', true))
    render(App)
    await screen.findByRole('heading', { name: 'Engineering' })
    expect(screen.queryByRole('button', { name: 'Turn on tickets' })).toBeNull()
  })

  it('Turn on tickets switches them on in one click and offers Open tickets', async () => {
    const puts = []
    as(member, (url, init) => {
      if (url === '/api/spaces/eng') return json(200, { space: { ...view('admin'), tickets_enabled: false } })
      if (url === '/api/spaces/eng/tickets/settings' && init?.method === 'PUT') {
        puts.push(JSON.parse(init.body))
        return json(200, { enabled: true, prefix: 'ENG' })
      }
    })
    render(App)
    await fireEvent.click(await screen.findByRole('button', { name: 'Turn on tickets' }))
    expect(await screen.findByText('Tickets are on. The first key is ENG-1.')).toBeTruthy()
    expect(puts).toEqual([{ enabled: true }])
    expect(screen.queryByRole('button', { name: 'Turn on tickets' })).toBeNull()
    expect(screen.queryByText('Tickets are off in this space.')).toBeNull()
    await fireEvent.click(screen.getByRole('button', { name: 'Open tickets' }))
    expect(location.pathname).toBe('/s/eng/tickets')
  })

  it('Turn on tickets says so and stays when the server refuses', async () => {
    as(member, (url, init) => {
      if (url === '/api/spaces/eng') return json(200, { space: { ...view('admin'), tickets_enabled: false } })
      if (url === '/api/spaces/eng/tickets/settings') return json(500, { code: 'storage', message: 'x' })
    })
    render(App)
    await fireEvent.click(await screen.findByRole('button', { name: 'Turn on tickets' }))
    expect((await screen.findByText('Tickets are still off. Check your connection and try again.')).getAttribute('role')).toBe('alert')
    expect(screen.getByRole('button', { name: 'Turn on tickets' })).toBeTruthy()
  })

  it('Space settings sits in the header row after the space title', async () => {
    as(member, (url) => url === '/api/spaces/eng' && json(200, { space: view('admin') }))
    render(App)
    const title = await screen.findByRole('heading', { name: 'Engineering' })
    const settings = within(screen.getByRole('main')).getByRole('link', { name: 'Space settings' })
    expect(title.compareDocumentPosition(settings) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    expect(settings.parentElement).toBe(title.parentElement)
  })

  it('viewers get a plain line and no button', async () => {
    as(member, (url) => url === '/api/spaces/eng' && json(200, { space: view('viewer') }))
    render(App)
    expect(await screen.findByText('This space has no pages yet.')).toBeTruthy()
    expect(screen.queryByRole('button', { name: 'Create the first page' })).toBeNull()
    expect(screen.getByText(/An editor of this space can add the first page/)).toBeTruthy()
  })

  it('a space you cannot see reads as not found, and a server error offers Try again', async () => {
    as(member, (url) => url === '/api/spaces/eng' && json(404, { code: 'not_found', message: 'x' }))
    const first = render(App)
    expect(await screen.findByText("This page doesn't exist, or you don't have access to it.")).toBeTruthy()
    first.unmount()

    as(member, () => json(500, { code: 'storage', message: 'x' }))
    render(App)
    expect(await screen.findByText(/Couldn't load this space/)).toBeTruthy()
    expect(screen.getByRole('button', { name: 'Try again' })).toBeTruthy()
  })

  it('shows the page tree in the sidebar and lists top-level pages when populated', async () => {
    as(member, (url) => {
      if (url === '/api/spaces/eng') return json(200, { space: view('editor') })
      if (url === '/api/spaces/eng/tree') {
        return json(200, {
          pages: [
            { id: 1, parent_id: null, title: 'Guides', slug: 'guides', position: 0 },
            { id: 2, parent_id: 1, title: 'Setup', slug: 'setup', position: 0 },
          ],
        })
      }
    })
    render(App)
    const tree = await screen.findByRole('tree', { name: 'Pages' })
    expect(within(tree).getByRole('treeitem', { name: 'Guides' })).toBeTruthy()
    expect(within(screen.getByRole('main')).getByRole('link', { name: 'Guides' })).toBeTruthy()
    expect(screen.getByText('1 subpage')).toBeTruthy()
  })
})
