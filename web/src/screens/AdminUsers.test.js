import { describe, it, expect, beforeEach, vi } from 'vitest'
import { render, screen, fireEvent, waitFor, within } from '@testing-library/svelte'
import App from '../App.svelte'
import { route } from '../app/router.svelte.js'
import { session } from '../app/session.svelte.js'
import { exactTime } from '../app/time.js'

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
    await fireEvent.click(await screen.findByRole('button', { name: /^Account menu/ }))
    const link = screen.getByRole('link', { name: 'Administration' })
    expect(link.getAttribute('href')).toBe('/admin/users')
    first.unmount()

    as(member, (url) => url === '/api/spaces' && json(200, { spaces: [] }))
    render(App)
    await screen.findByText('Your spaces')
    await fireEvent.click(await screen.findByRole('button', { name: /^Account menu/ }))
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
    await fireEvent.click(within(dialog).getByRole('radio', { name: 'Temporary password' }))
    expect(within(dialog).getByText(/must change it when they first log in/)).toBeTruthy()
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Create user' }))

    expect(await within(dialog).findByText('once-only-temp-password-xyz')).toBeTruthy()
    expect(within(dialog).getByText("Copy it now. You won't see this password again.")).toBeTruthy()
    expect(within(dialog).getByRole('button', { name: 'Copy password' })).toBeTruthy()
    await waitFor(() => expect(document.activeElement).toBe(within(dialog).getByRole('button', { name: 'Copy password' })))

    const post = globalThis.fetch.mock.calls.filter(([, i]) => i?.method === 'POST').at(-1)
    expect(JSON.parse(post[1].body)).toEqual({
      username: 'carol',
      display_name: 'Carol',
      is_site_admin: true,
      sign_in_link: false,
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

describe('Create user with a sign-in link', () => {
  beforeEach(() => visit('/admin/users'))

  it('defaults to a sign-in link and shows it once with Copy and the expiry', async () => {
    as(admin, (url, init) => {
      if (url === '/api/admin/users' && init?.method === 'POST') {
        const body = JSON.parse(init.body)
        return json(201, {
          user: { ...sampleUsers[0], id: 4, username: body.username, display_name: body.display_name },
          link: { url: 'https://wiki.example.com/welcome/abc123', expires_at: 999 },
        })
      }
      if (url === '/api/admin/users') return json(200, { users: [sampleUsers[0]], next_cursor: null })
    })
    render(App)
    await screen.findByRole('table', { name: 'Users' })
    await fireEvent.click(screen.getByRole('button', { name: 'Create user' }))
    const dialog = await screen.findByRole('dialog', { name: 'Create a user' })
    const link = within(dialog).getByRole('radio', { name: 'Sign-in link' })
    expect(link.getAttribute('aria-checked')).toBe('true')
    expect(within(dialog).getByText(/Nothing to read out loud/)).toBeTruthy()

    await fireEvent.input(within(dialog).getByLabelText('Username'), { target: { value: 'dana' } })
    await fireEvent.input(within(dialog).getByLabelText('Display name'), { target: { value: 'Dana Whitfield' } })
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Create user' }))

    expect(await within(dialog).findByText('https://wiki.example.com/welcome/abc123')).toBeTruthy()
    expect(within(dialog).getByText(/The link works once and expires in 7 days\./)).toBeTruthy()
    expect(within(dialog).getByRole('button', { name: 'Copy link' })).toBeTruthy()
    await waitFor(() => expect(document.activeElement).toBe(within(dialog).getByRole('button', { name: 'Copy link' })))
    expect(within(dialog).queryByText('Temporary password')).toBeNull()
    const post = globalThis.fetch.mock.calls.filter(([, i]) => i?.method === 'POST').at(-1)
    expect(JSON.parse(post[1].body)).toEqual({
      username: 'dana',
      display_name: 'Dana Whitfield',
      is_site_admin: false,
      sign_in_link: true,
    })

    await fireEvent.click(within(dialog).getByRole('button', { name: 'Done' }))
    expect(screen.queryByText('https://wiki.example.com/welcome/abc123')).toBeNull()
  })
})

describe('Administration dates', () => {
  it('shows the last login the way the rest of the app does, with the exact time in the tooltip', async () => {
    visit('/admin/users')
    as(admin, (url) => url === '/api/admin/users' && json(200, { users: sampleUsers, next_cursor: null }))
    render(App)
    const table = await screen.findByRole('table', { name: 'Users' })
    const time = within(table).getAllByText(/ago$/)[0]
    expect(time.tagName).toBe('TIME')
    expect(time.getAttribute('title')).toBe(exactTime(1700000000))
    expect(table.textContent).not.toMatch(/\d+:\d+:\d+/)
  })

  it('user detail says when they last logged in in words, with the exact time under it', async () => {
    visit('/admin/users/alice')
    as(admin, (url) => url === '/api/admin/users/alice' && json(200, { user: sampleUsers[0], spaces: [], groups: [] }))
    render(App)
    await screen.findByRole('heading', { name: 'Alice Admin' })
    expect(screen.getByText(/ago$/)).toBeTruthy()
    expect(screen.getByText(exactTime(1700000000))).toBeTruthy()
  })
})

describe('Admin User detail', () => {
  it('makes a sign-in link for an active user and shows it once', async () => {
    visit('/admin/users/bob')
    const bobActive = { ...sampleUsers[1], status: 'active', deactivated_at: null }
    as(admin, (url, init) => {
      if (url === '/api/admin/users/bob' && (!init?.method || init.method === 'GET')) {
        return json(200, { user: bobActive, spaces: [], groups: [] })
      }
      if (url === '/api/admin/users/bob/sign-in-link' && init?.method === 'POST') {
        return json(200, { user: bobActive, link: { url: 'https://wiki.example.com/welcome/xyz789', expires_at: 999 } })
      }
    })
    render(App)
    await screen.findByRole('heading', { name: 'Bob Builder' })
    const make = screen.getByRole('button', { name: 'Make a sign-in link' })
    make.focus()
    await fireEvent.click(make)
    make.disabled = false
    make.blur() // a browser drops focus when the busy button disables; happy-dom does not
    const reveal = await screen.findByRole('dialog', { name: 'Sign-in link' })
    expect(within(reveal).getByText('https://wiki.example.com/welcome/xyz789')).toBeTruthy()
    expect(within(reveal).getByText(/The link works once and expires in 7 days\./)).toBeTruthy()
    expect(within(reveal).getByText(/Their older links stop working/)).toBeTruthy()
    expect(within(reveal).getByRole('button', { name: 'Copy link' })).toBeTruthy()
    await fireEvent.click(within(reveal).getByRole('button', { name: 'Done' }))
    expect(screen.queryByText('https://wiki.example.com/welcome/xyz789')).toBeNull()
    await waitFor(() => expect(document.activeElement).toBe(make))
  })

  it('offers no sign-in link for a deactivated user, and shows the server message when it is refused', async () => {
    visit('/admin/users/bob')
    as(admin, (url, init) => {
      if (url === '/api/admin/users/bob' && (!init?.method || init.method === 'GET')) {
        return json(200, { user: sampleUsers[1], spaces: [], groups: [] })
      }
    })
    const first = render(App)
    await screen.findByRole('heading', { name: 'Bob Builder' })
    expect(screen.queryByRole('button', { name: 'Make a sign-in link' })).toBeNull()
    first.unmount()

    const bobActive = { ...sampleUsers[1], status: 'active', deactivated_at: null }
    as(admin, (url, init) => {
      if (url === '/api/admin/users/bob' && (!init?.method || init.method === 'GET')) {
        return json(200, { user: bobActive, spaces: [], groups: [] })
      }
      if (url === '/api/admin/users/bob/sign-in-link') {
        return json(422, { code: 'invalid', message: 'Turn this account back on before making a sign-in link.' })
      }
    })
    render(App)
    await fireEvent.click(await screen.findByRole('button', { name: 'Make a sign-in link' }))
    expect(await screen.findByText('Turn this account back on before making a sign-in link.')).toBeTruthy()
  })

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

  it('resets password via ConfirmDialog and reveals temporary password once', async () => {
    visit('/admin/users/bob')
    const bobActive = { ...sampleUsers[1], status: 'active', deactivated_at: null, must_change_password: false }
    as(admin, (url, init) => {
      if (url === '/api/admin/users/bob' && (!init?.method || init.method === 'GET')) {
        return json(200, { user: bobActive, spaces: [], groups: [] })
      }
      if (url === '/api/admin/users/bob/reset-password' && init?.method === 'POST') {
        return json(200, {
          user: { ...bobActive, must_change_password: true },
          temporary_password: 'reset-once-secret-abc',
        })
      }
    })

    render(App)
    await screen.findByRole('heading', { name: 'Bob Builder' })

    const reset = screen.getByRole('button', { name: 'Reset password' })
    reset.focus()
    await fireEvent.click(reset)
    const confirm = await screen.findByRole('dialog', { name: 'Reset password' })
    expect(within(confirm).getByText(/End Bob Builder's open sessions/)).toBeTruthy()

    await fireEvent.click(within(confirm).getByRole('button', { name: 'Reset password' }))
    const reveal = await screen.findByRole('dialog', { name: 'Temporary password' })
    expect(within(reveal).getByText('reset-once-secret-abc')).toBeTruthy()
    expect(within(reveal).getByText("Copy it now. You won't see this password again.")).toBeTruthy()
    expect(within(reveal).getByRole('button', { name: 'Copy password' })).toBeTruthy()

    await fireEvent.click(within(reveal).getByRole('button', { name: 'Done' }))
    expect(screen.queryByText('reset-once-secret-abc')).toBeNull()
    await waitFor(() => expect(document.activeElement).toBe(reset))
  })

  it('deactivates with ConfirmDialog, reactivates, and toggles site admin with revoke confirm', async () => {
    visit('/admin/users/bob')
    let bobUser = { ...sampleUsers[1], status: 'active', deactivated_at: null, is_site_admin: false }
    as(admin, (url, init) => {
      if (url === '/api/admin/users/bob' && (!init?.method || init.method === 'GET')) {
        return json(200, { user: bobUser, spaces: [], groups: [] })
      }
      if (url === '/api/admin/users/bob/deactivate' && init?.method === 'POST') {
        bobUser = { ...bobUser, status: 'deactivated', deactivated_at: 500 }
        return json(200, { user: bobUser })
      }
      if (url === '/api/admin/users/bob/reactivate' && init?.method === 'POST') {
        bobUser = { ...bobUser, status: 'active', deactivated_at: null }
        return json(200, { user: bobUser })
      }
      if (url === '/api/admin/users/bob/site-admin' && init?.method === 'PUT') {
        const body = JSON.parse(init.body)
        bobUser = { ...bobUser, is_site_admin: body.site_admin }
        return json(200, { user: bobUser })
      }
    })

    render(App)
    await screen.findByRole('heading', { name: 'Bob Builder' })

    // Deactivate with ConfirmDialog updates status in place.
    screen.getByRole('button', { name: 'Deactivate user' }).focus()
    await fireEvent.click(screen.getByRole('button', { name: 'Deactivate user' }))
    const deactDialog = await screen.findByRole('dialog', { name: 'Deactivate user' })
    await fireEvent.click(within(deactDialog).getByRole('button', { name: 'Deactivate user' }))
    expect(await screen.findByRole('button', { name: 'Reactivate user' })).toBeTruthy()
    expect(screen.getByText('Deactivated')).toBeTruthy()
    await waitFor(() => expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Reactivate user' })))

    // Reactivate updates status back in place.
    await fireEvent.click(screen.getByRole('button', { name: 'Reactivate user' }))
    expect(await screen.findByRole('button', { name: 'Deactivate user' })).toBeTruthy()
    expect(screen.getByText('Active')).toBeTruthy()

    // Granting site admin applies immediately.
    const adminSwitch = screen.getByRole('switch', { name: 'Site admin' })
    expect(adminSwitch.getAttribute('aria-checked')).toBe('false')
    adminSwitch.focus()
    await fireEvent.click(adminSwitch)
    // Never disabled for being busy: a browser would drop focus from it (F4).
    expect(adminSwitch.disabled).toBe(false)
    await waitFor(() => expect(adminSwitch.getAttribute('aria-checked')).toBe('true'))
    expect(document.activeElement).toBe(adminSwitch)

    // Revoking site admin asks for confirmation; Cancel keeps it On.
    await fireEvent.click(adminSwitch)
    const revokeDialog = await screen.findByRole('dialog', { name: 'Remove site admin access' })
    await fireEvent.click(within(revokeDialog).getByRole('button', { name: 'Cancel' }))
    expect(adminSwitch.getAttribute('aria-checked')).toBe('true')
    expect(
      globalThis.fetch.mock.calls.filter(([u, i]) => u.endsWith('/site-admin') && i?.method === 'PUT'),
    ).toHaveLength(1)

    // Confirming revoke turns it Off.
    await fireEvent.click(adminSwitch)
    const revokeAgain = await screen.findByRole('dialog', { name: 'Remove site admin access' })
    await fireEvent.click(within(revokeAgain).getByRole('button', { name: 'Remove site admin' }))
    await waitFor(() => expect(adminSwitch.getAttribute('aria-checked')).toBe('false'))
    expect(document.activeElement).toBe(adminSwitch)
  })

  it('disables own site admin switch and deactivate button with aria-describedby pointing to guard note', async () => {
    visit('/admin/users/alice')
    as(admin, (url) => {
      if (url === '/api/admin/users/alice') {
        return json(200, { user: sampleUsers[0], spaces: [], groups: [] })
      }
    })

    render(App)
    await screen.findByRole('heading', { name: 'Alice Admin' })

    const adminSwitch = screen.getByRole('switch', { name: 'Site admin' })
    const deactivateBtn = screen.getByRole('button', { name: 'Deactivate user' })
    expect(adminSwitch.disabled).toBe(true)
    expect(deactivateBtn.disabled).toBe(true)

    const switchDesc = adminSwitch.getAttribute('aria-describedby')
    const btnDesc = deactivateBtn.getAttribute('aria-describedby')
    expect(switchDesc).toBeTruthy()
    expect(btnDesc).toBe(switchDesc)
    expect(document.getElementById(switchDesc)?.textContent).toBe(
      'You cannot remove your own site admin access or deactivate your own account.',
    )
  })

  it('shows FormAlert when the server refuses an action with 422', async () => {
    visit('/admin/users/bob')
    const bobAdmin = { ...sampleUsers[1], status: 'active', deactivated_at: null, is_site_admin: true }
    as(admin, (url, init) => {
      if (url === '/api/admin/users/bob' && (!init?.method || init.method === 'GET')) {
        return json(200, { user: bobAdmin, spaces: [], groups: [] })
      }
      if (url === '/api/admin/users/bob/deactivate' && init?.method === 'POST') {
        return json(422, { code: 'invalid', message: 'The site needs at least one active site admin.' })
      }
    })

    render(App)
    await screen.findByRole('heading', { name: 'Bob Builder' })

    await fireEvent.click(screen.getByRole('button', { name: 'Deactivate user' }))
    const dialog = await screen.findByRole('dialog', { name: 'Deactivate user' })
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Deactivate user' }))

    const alert = await screen.findByRole('alert')
    expect(alert.textContent).toContain('The site needs at least one active site admin.')
    expect(screen.getByText('Active')).toBeTruthy()
  })
})
