import { describe, it, expect, beforeEach, vi } from 'vitest'
import { render, screen, fireEvent, waitFor } from '@testing-library/svelte'
import App from '../App.svelte'
import { route } from '../app/router.svelte.js'
import { session } from '../app/session.svelte.js'

const json = (status, body) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })

const GONE = 'This link has expired or was already used. Ask your admin for a new one.'
const dana = { id: 9, username: 'dana', display_name: 'Dana Whitfield', is_site_admin: false, must_change_password: false }

function visit(token = 'abc123') {
  history.replaceState(null, '', `/welcome/${token}`)
  route.path = location.pathname
  route.search = ''
  session.status = 'loading'
  session.user = null
}

// A server: `/api/me` says nobody is signed in until the password is saved.
function server({ peek = () => json(200, { display_name: 'Dana Whitfield', username: 'dana' }), post = () => json(200, { user: dana }) } = {}) {
  const state = { calls: [], signedIn: false }
  globalThis.fetch = vi.fn(async (url, init = {}) => {
    state.calls.push([init.method ?? 'GET', url, init.body ? JSON.parse(init.body) : undefined])
    if (url === '/api/me') return state.signedIn ? json(200, { user: dana }) : json(401, { code: 'unauthenticated', message: 'x' })
    if (url.startsWith('/api/welcome/') && init.method === 'POST') {
      const res = post(url, init)
      if (res.ok) state.signedIn = true
      return res
    }
    if (url.startsWith('/api/welcome/')) return peek(url)
    return json(200, { spaces: [] })
  })
  return state
}

describe('Welcome (sign-in link)', () => {
  beforeEach(() => visit())

  it('greets the person by name, needs no session, and sets the password then lands on Home', async () => {
    const s = server()
    render(App)
    expect(await screen.findByRole('heading', { name: 'Welcome, Dana Whitfield' })).toBeTruthy()
    expect(s.calls.some(([, url]) => url === '/api/welcome/abc123')).toBe(true)
    expect(screen.getByText('Your username is dana. You will use it to log in next time.')).toBeTruthy()
    await waitFor(() => expect(document.activeElement).toBe(screen.getByLabelText('New password')))
    expect(document.title).toContain('Welcome')
    expect(document.title).not.toContain('abc123')

    // The same rules as every other new-password pair: nothing is sent until both are right.
    await fireEvent.input(screen.getByLabelText('New password'), { target: { value: 'short' } })
    await fireEvent.input(screen.getByLabelText('New password again'), { target: { value: 'other' } })
    await fireEvent.click(screen.getByRole('button', { name: 'Save password and sign in' }))
    expect(screen.getByText('Use at least 12 characters.')).toBeTruthy()
    expect(screen.getByText('The two passwords do not match.')).toBeTruthy()
    expect(s.calls.some(([m]) => m === 'POST')).toBe(false)

    await fireEvent.input(screen.getByLabelText('New password'), { target: { value: 'a long enough password' } })
    await fireEvent.input(screen.getByLabelText('New password again'), { target: { value: 'a long enough password' } })
    await fireEvent.click(screen.getByRole('button', { name: 'Save password and sign in' }))
    await waitFor(() => expect(route.path).toBe('/'))
    expect(s.calls.find(([m]) => m === 'POST')).toEqual(['POST', '/api/welcome/abc123', { new_password: 'a long enough password' }])
    expect(session.status).toBe('in')
    expect(session.user.username).toBe('dana')
  })

  it('shows one message for an expired or used link, and offers Log in', async () => {
    server({ peek: () => json(404, { code: 'link_invalid', message: GONE }) })
    render(App)
    expect(await screen.findByRole('heading', { name: "This link can't be used" })).toBeTruthy()
    expect(screen.getByText(GONE)).toBeTruthy()
    expect(screen.getByRole('link', { name: 'Go to log in' }).getAttribute('href')).toBe('/login')
    expect(screen.queryByLabelText('New password')).toBeNull()
    expect(route.path).toBe('/welcome/abc123')
  })

  it('says it could not check the link when the server cannot be reached, and retries', async () => {
    let up = false
    server({ peek: () => (up ? json(200, { display_name: 'Dana Whitfield' }) : json(500, { code: 'storage', message: 'x' })) })
    render(App)
    expect(await screen.findByText("Couldn't check this link.")).toBeTruthy()
    up = true
    await fireEvent.click(screen.getByRole('button', { name: 'Try again' }))
    expect(await screen.findByRole('heading', { name: 'Welcome, Dana Whitfield' })).toBeTruthy()
  })

  it('keeps the form when saving fails, and turns into the expired message if the link was used meanwhile', async () => {
    let answer = json(500, { code: 'storage', message: 'x' })
    server({ post: () => answer })
    render(App)
    await screen.findByRole('heading', { name: 'Welcome, Dana Whitfield' })
    await fireEvent.input(screen.getByLabelText('New password'), { target: { value: 'a long enough password' } })
    await fireEvent.input(screen.getByLabelText('New password again'), { target: { value: 'a long enough password' } })
    await fireEvent.click(screen.getByRole('button', { name: 'Save password and sign in' }))
    expect(await screen.findByText('Password not saved.')).toBeTruthy()
    expect(screen.getByText('Check your connection and try again. Your link still works.')).toBeTruthy()
    expect(screen.getByLabelText('New password').value).toBe('a long enough password')
    expect(route.path).toBe('/welcome/abc123')

    answer = json(404, { code: 'link_invalid', message: GONE })
    await fireEvent.click(screen.getByRole('button', { name: 'Save password and sign in' }))
    expect(await screen.findByText(GONE)).toBeTruthy()
  })
})
