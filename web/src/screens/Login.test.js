import { describe, it, expect, beforeEach, vi } from 'vitest'
import { render, screen, fireEvent, waitFor } from '@testing-library/svelte'
import { tick } from 'svelte'
import App from '../App.svelte'
import { route } from '../app/router.svelte.js'
import { session, safeNext } from '../app/session.svelte.js'

const json = (status, body) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })
const alice = { id: 1, username: 'alice', display_name: 'Alice', is_site_admin: true }

function visit(path) {
  history.replaceState(null, '', path)
  route.path = location.pathname
}

// Routes the mocked backend: /api/me answers 401 until a login succeeded.
function backend({ login } = {}) {
  let loggedIn = false
  globalThis.fetch = vi.fn(async (url) => {
    if (url === '/api/me') return loggedIn ? json(200, { user: alice }) : json(401, { code: 'unauthenticated', message: 'x' })
    if (url === '/api/spaces') return json(200, { spaces: [] })
    if (url === '/api/login') {
      const res = login()
      loggedIn = res.status === 200
      return res
    }
    if (url === '/api/logout') {
      loggedIn = false
      return json(200, { ok: true })
    }
    return json(404, { code: 'not_found', message: 'not found' })
  })
}

async function fill(user, pw) {
  if (user) await fireEvent.input(screen.getByLabelText('Username'), { target: { value: user } })
  if (pw) await fireEvent.input(screen.getByLabelText('Password'), { target: { value: pw } })
  await fireEvent.click(screen.getByRole('button', { name: 'Log in' }))
}

describe('Login', () => {
  beforeEach(() => {
    session.status = 'loading'
    session.user = null
    visit('/')
  })

  it('puts focus in the username field when it opens', async () => {
    backend()
    visit('/login')
    render(App)
    const field = await screen.findByLabelText('Username')
    await waitFor(() => expect(document.activeElement).toBe(field))
  })

  it('sends a logged-out visitor to Login and remembers the page they asked for', async () => {
    backend()
    visit('/eng/deploy?tab=1')
    render(App)
    await waitFor(() => expect(location.pathname).toBe('/login'))
    expect(new URLSearchParams(location.search).get('next')).toBe('/eng/deploy?tab=1')
    expect(await screen.findByRole('heading', { name: 'Log in' })).toBeTruthy()
    expect(screen.getByText(/Ask a site admin to reset it/)).toBeTruthy()
  })

  it('lands on the originally requested page after a good login', async () => {
    backend({ login: () => json(200, { user: alice }) })
    visit('/login?next=%2Feng%2Fdeploy')
    render(App)
    await screen.findByLabelText('Username')
    await fill('alice', 'correct horse battery')
    await waitFor(() => expect(location.pathname).toBe('/eng/deploy'))
    expect(globalThis.fetch).toHaveBeenCalledWith('/api/login', expect.objectContaining({ method: 'POST' }))
  })

  it('goes to the empty Home shell when there is no next page', async () => {
    backend({ login: () => json(200, { user: alice }) })
    visit('/login')
    render(App)
    await screen.findByLabelText('Username')
    await fill('alice', 'correct horse battery')
    await waitFor(() => expect(screen.getByRole('heading', { name: 'Your spaces' })).toBeTruthy())
    expect(screen.getByText(/Create the first space/)).toBeTruthy()
    expect(await screen.findByRole('button', { name: 'Account menu, Alice' })).toBeTruthy()
  })

  it('shows one message for wrong credentials, in an alert, and clears the password', async () => {
    backend({ login: () => json(401, { code: 'bad_credentials', message: 'x' }) })
    visit('/login')
    render(App)
    await screen.findByLabelText('Username')
    await fill('alice', 'nope nope nope')
    const alert = await screen.findByRole('alert')
    expect(alert.textContent).toContain('Wrong username or password. Check both and try again.')
    expect(screen.getByLabelText('Password').value).toBe('')
    expect(screen.getByLabelText('Username').value).toBe('alice')
  })

  it('names the time a lockout ends', async () => {
    const until = Math.floor(Date.now() / 1000) + 900
    backend({ login: () => json(423, { code: 'locked', message: 'x', until }) })
    visit('/login')
    render(App)
    await screen.findByLabelText('Username')
    await fill('alice', 'nope nope nope')
    const alert = await screen.findByRole('alert')
    const time = new Date(until * 1000).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })
    expect(alert.textContent).toContain('Account locked.')
    expect(alert.textContent).toContain(`Try again at ${time}.`)
  })

  it('gives a deactivated account its own message', async () => {
    backend({ login: () => json(403, { code: 'deactivated', message: 'x' }) })
    visit('/login')
    render(App)
    await screen.findByLabelText('Username')
    await fill('alice', 'correct horse battery')
    const alert = await screen.findByRole('alert')
    expect(alert.textContent).toContain('Account deactivated.')
    expect(alert.textContent).toContain('Ask a site admin')
  })

  it('says when the server cannot be reached', async () => {
    backend({ login: () => json(401, {}) })
    visit('/login')
    render(App)
    await screen.findByLabelText('Username')
    globalThis.fetch.mockRejectedValueOnce(new Error('offline'))
    await fill('alice', 'correct horse battery')
    expect((await screen.findByRole('alert')).textContent).toContain("Couldn't reach the server")
  })

  it('asks for missing fields under the field without calling the server', async () => {
    backend()
    visit('/login')
    render(App)
    await screen.findByLabelText('Username')
    await fill('', '')
    expect(screen.getByText('Enter your username.')).toBeTruthy()
    expect(screen.getByText('Enter your password.')).toBeTruthy()
    expect(screen.getByLabelText('Username').getAttribute('aria-invalid')).toBe('true')
    expect(globalThis.fetch).not.toHaveBeenCalledWith('/api/login', expect.anything())
  })

  it('log out ends the session and returns to Login', async () => {
    backend({ login: () => json(200, { user: alice }) })
    visit('/login')
    render(App)
    await screen.findByLabelText('Username')
    await fill('alice', 'correct horse battery')
    await screen.findByRole('heading', { name: 'Your spaces' })
    await fireEvent.click(await screen.findByRole('button', { name: 'Account menu, Alice' }))
    await fireEvent.click(screen.getByRole('button', { name: 'Log out' }))
    await waitFor(() => expect(location.pathname).toBe('/login'))
    expect(globalThis.fetch).toHaveBeenCalledWith('/api/logout', expect.objectContaining({ method: 'POST' }))
  })
})

describe('safeNext', () => {
  it('keeps same-site paths and drops anything else', () => {
    expect(safeNext('/eng/deploy?x=1')).toBe('/eng/deploy?x=1')
    for (const bad of [null, '', 'https://evil.example', '//evil.example', '/\\evil', 'javascript:1', '/login', '/login?next=/']) {
      expect(safeNext(bad)).toBe('/')
    }
  })
})
