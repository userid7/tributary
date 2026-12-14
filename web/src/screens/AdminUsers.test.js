import { describe, it, expect, beforeEach, vi } from 'vitest'
import { render, screen, fireEvent, waitFor, within } from '@testing-library/svelte'
import App from '../App.svelte'
import { route } from '../app/router.svelte.js'
import { session } from '../app/session.svelte.js'

const json = (status, body) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })

const admin = { id: 1, username: 'alice', display_name: 'Alice', is_site_admin: true }
const member = { id: 2, username: 'bob', display_name: 'Bob', is_site_admin: false }

const sampleUsers = [
  {
    id: 1,
    username: 'alice',
    display_name: 'Alice Admin',
    email: 'alice@example.com',
    is_site_admin: true,
    must_change_password: false,
    status: 'active',
    created_at: 100,
    deactivated_at: null,
    last_login_at: 1700000000,
  },
  {
    id: 2,
    username: 'bob',
    display_name: 'Bob Builder',
    email: null,
    is_site_admin: false,
    must_change_password: true,
    status: 'deactivated',
    created_at: 110,
    deactivated_at: 200,
    last_login_at: null,
  },
]

function visit(path) {
  history.replaceState(null, '', path)
  route.path = location.pathname
}

function as(user, handler) {
  session.status = 'in'
  session.user = user
  globalThis.fetch = vi.fn(async (url, init) => handler(url, init) ?? json(404, { code: 'not_found', message: 'not found' }))
}

describe('Admin access and Header link', () => {
  it('shows Administration link only to site admins', async () => {
    visit('/')
    as(admin, (url) => url === '/api/spaces' && json(200, { spaces: [] }))
    const first = render(App)
    const link = await screen.findByRole('link', { name: 'Administration' })
    expect(link.getAttribute('href')).toBe('/admin/users')
    first.unmount()

    as(member, (url) => url === '/api/spaces' && json(200, { spaces: [] }))
    render(App)
    await screen.findByText('Your spaces')
    expect(screen.queryByRole('link', { name: 'Administration' })).toBeNull()
  })

  it('shows Not found and never calls admin API when a non-admin visits /admin/users', async () => {
    visit('/admin/users')
    as(member, (url) => url === '/api/me' && json(200, { user: member }))
    render(App)
    expect(await screen.findByText("This page doesn't exist, or you don't have access to it.")).toBeTruthy()
    expect(globalThis.fetch.mock.calls.some(([u]) => String(u).startsWith('/api/admin'))).toBe(false)
  })
})

describe('Admin Users list', () => {
  beforeEach(() => visit('/admin/users'))

  it('shows loading rows after 300 ms, error with Try again, and renders users table', async () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
    let attempt = 0
    as(admin, (url) => {
      if (!url.startsWith('/api/admin/users')) return
      attempt++
      if (attempt === 1) return new Promise(() => {})
      if (attempt === 2) return json(500, { code: 'storage', message: 'x' })
      return json(200, { users: sampleUsers, next_cursor: null })
    })
    const first = render(App)
    await waitFor(() => expect(globalThis.fetch).toHaveBeenCalledTimes(1))
    expect(screen.queryByText('Loading users…')).toBeNull()
    await vi.advanceTimersByTimeAsync(300)
    expect(screen.getByText('Loading users…')).toBeTruthy()
    vi.useRealTimers()
    first.unmount()

    render(App)
    expect(await screen.findByText(/Couldn't load users/)).toBeTruthy()
    await fireEvent.click(screen.getByRole('button', { name: 'Try again' }))

    const table = await screen.findByRole('table', { name: 'Users' })
    const rows = within(table).getAllByRole('row')
    expect(rows).toHaveLength(3)
    expect(within(rows[1]).getByRole('link', { name: 'Alice Admin' }).getAttribute('href')).toBe('/admin/users/alice')
    expect(rows[1].textContent).toContain('alice')
    expect(rows[1].textContent).toContain('Yes')
    expect(rows[1].textContent).toContain('Active')
    expect(rows[2].textContent).toContain('Bob Builder')
    expect(rows[2].textContent).toContain('No')
    expect(rows[2].textContent).toContain('Deactivated')
    expect(rows[2].textContent).toContain('Never')
  })

  it('combines search and status filter, shows filtered empty state, and clears filters', async () => {
    as(admin, (url) => {
      if (url === '/api/admin/users') return json(200, { users: sampleUsers, next_cursor: null })
      if (url.startsWith('/api/admin/users?')) return json(200, { users: [], next_cursor: null })
    })
    render(App)
    await screen.findByRole('table', { name: 'Users' })

    await fireEvent.change(screen.getByLabelText('Status'), { target: { value: 'deactivated' } })
    await fireEvent.input(screen.getByLabelText('Search'), { target: { value: 'alice' } })

    await waitFor(() => {
      const calls = globalThis.fetch.mock.calls.map(([u]) => u)
      expect(calls.some((u) => u === '/api/admin/users?q=alice&status=deactivated')).toBe(true)
    })

    expect(await screen.findByText(/No users match "alice"/)).toBeTruthy()
    await fireEvent.click(screen.getByRole('button', { name: 'Clear search and filter' }))
    expect(await screen.findByRole('table', { name: 'Users' })).toBeTruthy()
  })

  it('paginates with cursor Load more', async () => {
    as(admin, (url) => {
      if (url === '/api/admin/users') return json(200, { users: [sampleUsers[0]], next_cursor: 'u1_616c696365' })
      if (url === '/api/admin/users?cursor=u1_616c696365') return json(200, { users: [sampleUsers[1]], next_cursor: null })
    })
    render(App)
    await screen.findByText('Alice Admin')
    const more = screen.getByRole('button', { name: 'Load more' })
    await fireEvent.click(more)
    expect(await screen.findByText('Bob Builder')).toBeTruthy()
    expect(screen.queryByRole('button', { name: 'Load more' })).toBeNull()
  })
})

describe('Create user flow', () => {
  beforeEach(() => visit('/admin/users'))

  it('validates fields, maps server 422, and reveals temporary password once', async () => {
    as(admin, (url, init) => {
      if (url === '/api/admin/users' && init?.method === 'POST') {
        const body = JSON.parse(init.body)
        if (body.username === 'taken') {
          return json(422, { code: 'invalid', message: 'That username is already taken. Choose another.' })
        }
        return json(201, {
          user: {
            id: 3,
            username: body.username,
            display_name: body.display_name,
            email: null,
            is_site_admin: body.is_site_admin,
            must_change_password: true,
            status: 'active',
            created_at: 300,
            deactivated_at: null,
            last_login_at: null,
          },
          temporary_password: 'once-only-temp-password-xyz',
        })
      }
      if (url === '/api/admin/users') return json(200, { users: [sampleUsers[0]], next_cursor: null })
    })

    render(App)
    await screen.findByRole('table', { name: 'Users' })
    await fireEvent.click(screen.getByRole('button', { name: 'Create user' }))
    const dialog = await screen.findByRole('dialog', { name: 'Create a user' })

    // Client-side validation prevents API call.
    await fireEvent.input(within(dialog).getByLabelText('Username'), { target: { value: 'Bad Name' } })
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Create user' }))
    expect(within(dialog).getByText('Username can only use lowercase letters, numbers and dashes.')).toBeTruthy()
    expect(within(dialog).getByText('Enter a display name.')).toBeTruthy()
    expect(globalThis.fetch.mock.calls.filter(([, i]) => i?.method === 'POST')).toHaveLength(0)

    // Server 422 duplicate maps under Username.
    await fireEvent.input(within(dialog).getByLabelText('Username'), { target: { value: 'taken' } })
    await fireEvent.input(within(dialog).getByLabelText('Display name'), { target: { value: 'Carol' } })
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Create user' }))
    expect(await within(dialog).findByText('That username is already taken. Choose another.')).toBeTruthy()

    // Successful create shows temporary password once with CopyButton and notice.
    await fireEvent.input(within(dialog).getByLabelText('Username'), { target: { value: 'carol' } })
    await fireEvent.click(within(dialog).getByRole('switch', { name: 'Site admin' }))
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Create user' }))

    expect(await within(dialog).findByText('once-only-temp-password-xyz')).toBeTruthy()
    expect(within(dialog).getByText("Copy it now. You won't see this password again.")).toBeTruthy()
    expect(within(dialog).getByRole('button', { name: 'Copy password' })).toBeTruthy()

    const post = globalThis.fetch.mock.calls.filter(([, i]) => i?.method === 'POST').at(-1)
    expect(JSON.parse(post[1].body)).toEqual({
      username: 'carol',
      display_name: 'Carol',
      is_site_admin: true,
    })

    // Closing clears the secret and returns to empty form if reopened.
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Done' }))
    expect(screen.queryByText('once-only-temp-password-xyz')).toBeNull()
    await fireEvent.click(screen.getByRole('button', { name: 'Create user' }))
    const reopened = await screen.findByRole('dialog', { name: 'Create a user' })
    expect(within(reopened).queryByText('once-only-temp-password-xyz')).toBeNull()
    expect(within(reopened).getByLabelText('Username').value).toBe('')
  })
})

describe('Admin User detail', () => {
  it('displays read-only profile, spaces with role, and groups', async () => {
    visit('/admin/users/bob')
    as(admin, (url) => {
      if (url === '/api/admin/users/bob') {
        return json(200, {
          user: sampleUsers[1],
          spaces: [{ key: 'eng', name: 'Engineering', role: 'editor' }],
          groups: [],
        })
      }
    })

    render(App)
    expect(await screen.findByRole('heading', { name: 'Bob Builder' })).toBeTruthy()
    expect(screen.getByText('bob')).toBeTruthy()
    expect(screen.getByText('Usernames cannot change.')).toBeTruthy()
    expect(screen.getByText('Not set')).toBeTruthy()
    expect(screen.getByText('Deactivated')).toBeTruthy()
    expect(screen.getByRole('link', { name: 'Engineering' }).getAttribute('href')).toBe('/s/eng')
    expect(screen.getByText('Editor')).toBeTruthy()
    expect(screen.getByText('This user is not in any groups.')).toBeTruthy()
  })

  it('shows Not found when the user does not exist', async () => {
    visit('/admin/users/nobody')
    as(admin, () => json(404, { code: 'not_found', message: 'not found' }))
    render(App)
    expect(await screen.findByText("This page doesn't exist, or you don't have access to it.")).toBeTruthy()
  })
})
