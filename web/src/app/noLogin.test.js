import { describe, it, expect, beforeEach, vi } from 'vitest'
import { render, screen, fireEvent } from '@testing-library/svelte'
import App from '../App.svelte'
import { route } from './router.svelte.js'
import { session } from './session.svelte.js'

const json = (status, body) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })
const owner = { id: 1, username: 'owner', display_name: 'Owner', email: null, is_site_admin: true, must_change_password: false }

function visit(path) {
  history.replaceState(null, '', path)
  route.path = location.pathname
}

function backend() {
  const calls = []
  globalThis.fetch = vi.fn(async (url) => {
    calls.push(url)
    if (url === '/api/me') return json(200, { user: owner, no_login: true })
    return json(404, { code: 'not_found', message: 'x' })
  })
  return calls
}

describe('no-login mode', () => {
  beforeEach(() => {
    session.status = 'loading'
    session.user = null
    session.noLogin = false
  })

  it('Profile has no password form and shows the create-key command instead of asking for keys', async () => {
    const calls = backend()
    visit('/profile')
    render(App)
    await screen.findByText('This Tributary runs without sign-in.')
    await screen.findByText('trib user create-key owner "My agent"')
    expect(screen.queryByLabelText('Current password')).toBeNull()
    expect(screen.queryByRole('button', { name: 'Connect an agent' })).toBeNull()
    expect(calls).not.toContain('/api/me/tokens')
  })

  it('Connect an agent shows the command too', async () => {
    backend()
    visit('/profile/agents/connect')
    render(App)
    await screen.findByText('trib user create-key owner "My agent"')
  })

  it('has no Log out, and Administration opens Spaces', async () => {
    backend()
    visit('/profile')
    render(App)
    await fireEvent.click(await screen.findByRole('button', { name: 'Account menu, Owner' }))
    expect(screen.getByRole('link', { name: 'Administration' }).getAttribute('href')).toBe('/admin/spaces')
    expect(screen.queryByRole('button', { name: 'Log out' })).toBeNull()
  })

  it('has no Users or Groups screens', async () => {
    backend()
    visit('/admin/users')
    render(App)
    await screen.findByText("This page doesn't exist, or you don't have access to it.")
    expect(screen.queryByRole('link', { name: 'Users' })).toBeNull()
    expect(screen.queryByRole('link', { name: 'Groups' })).toBeNull()
  })

  it('keeps them out of the admin navigation', async () => {
    backend()
    visit('/admin/spaces')
    render(App)
    await screen.findByRole('link', { name: 'Audit log' })
    expect(screen.queryByRole('link', { name: 'Users' })).toBeNull()
    expect(screen.queryByRole('link', { name: 'Groups' })).toBeNull()
  })
})
