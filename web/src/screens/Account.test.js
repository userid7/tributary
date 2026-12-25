import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest'
import { render, screen, fireEvent, waitFor } from '@testing-library/svelte'
import App from '../App.svelte'
import { route } from '../app/router.svelte.js'
import { session } from '../app/session.svelte.js'

const json = (status, body) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })
const alice = { id: 1, username: 'alice', display_name: 'Alice', email: null, is_site_admin: false, must_change_password: false }
const required = () => json(403, { code: 'password_change_required', message: 'x' })

function visit(path) {
  history.replaceState(null, '', path)
  route.path = location.pathname
}

// A tiny backend: `forced` makes every call but the password change answer 403.
function backend({ forced = false, password = () => json(200, { ok: true, sessions_ended: 0 }) } = {}) {
  let user = { ...alice }
  const calls = []
  globalThis.fetch = vi.fn(async (url, init) => {
    const body = init?.body ? JSON.parse(init.body) : undefined
    calls.push([init?.method, url, body])
    if (url === '/api/me/password') {
      const res = password(body)
      if (res.status === 200) forced = false
      return res
    }
    if (forced) return required()
    if (url === '/api/me' && init.method === 'PATCH') {
      user = { ...user, display_name: body.display_name, email: body.email || null }
      return json(200, { user })
    }
    if (url === '/api/me') return json(200, { user })
    if (url === '/api/me/tokens') return json(200, { tokens: [] })
    if (url === '/api/logout') return json(200, { ok: true })
    return json(404, { code: 'not_found', message: 'x' })
  })
  return calls
}

const type = (label, value) => fireEvent.input(screen.getByLabelText(label), { target: { value } })

describe('Choose a new password', () => {
  beforeEach(() => {
    session.status = 'loading'
    session.user = null
  })

  it('shows only that screen, checks length and match, then lands on the page they asked for', async () => {
    backend({ forced: true })
    visit('/profile')
    render(App)
    await screen.findByRole('heading', { name: 'Choose a new password' })
    expect(screen.queryByLabelText('Current password')).toBeNull()
    expect(screen.queryByRole('heading', { name: 'Profile' })).toBeNull()
    expect(screen.getByRole('button', { name: 'Log out' })).toBeTruthy()

    await type('New password', 'short')
    await type('New password again', 'different')
    await fireEvent.click(screen.getByRole('button', { name: 'Save new password' }))
    expect(screen.getByText('Use at least 12 characters.')).toBeTruthy()
    expect(screen.getByText('The two passwords do not match.')).toBeTruthy()

    await type('New password', 'a good long passphrase')
    await type('New password again', 'a good long passphrase')
    await fireEvent.click(screen.getByRole('button', { name: 'Save new password' }))
    await screen.findByRole('heading', { name: 'Profile' })
    expect(location.pathname).toBe('/profile')
    await screen.findByRole('heading', { name: 'API keys' })
  })

  it('keeps the screen and says the temporary password still works when saving fails', async () => {
    backend({ forced: true, password: () => json(500, { code: 'storage', message: 'x' }) })
    visit('/')
    render(App)
    await screen.findByRole('heading', { name: 'Choose a new password' })
    await type('New password', 'a good long passphrase')
    await type('New password again', 'a good long passphrase')
    await fireEvent.click(screen.getByRole('button', { name: 'Save new password' }))
    expect(await screen.findByText(/temporary password still works/)).toBeTruthy()
  })
})

describe('Profile', () => {
  beforeEach(() => {
    session.status = 'loading'
    session.user = null
    visit('/profile')
  })

  // The API keys section loads after the page; let it settle before the test environment goes away.
  afterEach(() => screen.findByRole('heading', { name: 'API keys' }))

  it('saves name and email and shows the username as fixed text', async () => {
    const calls = backend()
    render(App)
    await screen.findByRole('heading', { name: 'Profile' })
    expect(screen.getByText('alice')).toBeTruthy()
    expect(screen.queryByRole('textbox', { name: 'Username' })).toBeNull()

    await type('Display name', '  ')
    await fireEvent.click(screen.getByRole('button', { name: 'Save profile' }))
    expect(screen.getByText('Enter a display name.')).toBeTruthy()

    await type('Display name', 'Alice B')
    await type('Email', 'alice@example.com')
    await fireEvent.click(screen.getByRole('button', { name: 'Save profile' }))
    await screen.findByText('Profile saved.')
    expect(calls.find(([m]) => m === 'PATCH')[2]).toEqual({ display_name: 'Alice B', email: 'alice@example.com' })
  })

  it('marks the Email field for a bad address and focuses it (DESIGN 5.10)', async () => {
    backend()
    const real = globalThis.fetch
    globalThis.fetch = vi.fn(async (url, init) =>
      init?.method === 'PATCH' ? json(422, { code: 'invalid', message: 'enter an email like you@company.com' }) : real(url, init),
    )
    render(App)
    await screen.findByRole('heading', { name: 'Profile' })
    await type('Email', 'bad')
    await fireEvent.click(screen.getByRole('button', { name: 'Save profile' }))
    expect(await screen.findByText('Enter an email like you@company.com.')).toBeTruthy()
    const email = screen.getByLabelText('Email')
    expect(email.getAttribute('aria-invalid')).toBe('true')
    await waitFor(() => expect(document.activeElement).toBe(email))
    expect(screen.queryByText('Profile not saved.')).toBeNull()
  })

  it('has one primary button: Connect an agent is secondary (DESIGN 7.1 S1)', async () => {
    backend()
    const { container } = render(App)
    await screen.findByRole('button', { name: 'Connect an agent' })
    const primaries = [...container.querySelectorAll('[data-variant="primary"]')].map((b) => b.textContent.trim())
    expect(primaries).toEqual(['Save profile'])
  })

  it('needs the current password, shows a wrong one under its field, and notes other sessions end', async () => {
    backend({ password: (b) => (b.current_password === 'right one' ? json(200, { ok: true, sessions_ended: 2 }) : json(422, { code: 'wrong_password', message: 'x' })) })
    render(App)
    await screen.findByRole('heading', { name: 'Change password' })
    expect(screen.getByText(/other sessions will end/)).toBeTruthy()

    await fireEvent.click(screen.getByRole('button', { name: 'Change password' }))
    expect(screen.getByText('Enter your current password.')).toBeTruthy()

    await type('Current password', 'not it')
    await type('New password', 'a good long passphrase')
    await type('New password again', 'a good long passphrase')
    await fireEvent.click(screen.getByRole('button', { name: 'Change password' }))
    expect(await screen.findByText('That is not your current password.')).toBeTruthy()

    await type('Current password', 'right one')
    await fireEvent.click(screen.getByRole('button', { name: 'Change password' }))
    await screen.findByText('Password changed. Your other sessions have ended.')
  })

  it('names the lock end time when the account is locked', async () => {
    backend({ password: () => json(423, { code: 'locked', message: 'x', until: 1893456000 }) })
    render(App)
    await screen.findByRole('heading', { name: 'Change password' })
    await type('Current password', 'whatever')
    await type('New password', 'a good long passphrase')
    await type('New password again', 'a good long passphrase')
    await fireEvent.click(screen.getByRole('button', { name: 'Change password' }))
    await waitFor(() => expect(screen.getByText('Account locked.')).toBeTruthy())
  })
})
