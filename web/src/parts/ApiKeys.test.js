import { describe, it, expect, vi, beforeEach } from 'vitest'
import { render, screen, fireEvent, waitFor, within } from '@testing-library/svelte'
import ApiKeys from './ApiKeys.svelte'
import App from '../App.svelte'
import { route } from '../app/router.svelte.js'
import { session } from '../app/session.svelte.js'

const json = (status, body) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })
const now = Math.floor(Date.now() / 1000)
const claude = { id: 1, name: 'Claude Code', created_at: now - 86400, last_used_at: now - 60, client_last_seen: 'claude-code' }
const codex = { id: 2, name: 'Codex', created_at: now - 3600, last_used_at: null, client_last_seen: null }

// A tiny backend for /api/me/tokens. `list` is mutable so a refresh sees creates and revokes.
function backend({ list = [claude, codex], listStatus = 200, create, revoke, gate } = {}) {
  const calls = []
  globalThis.fetch = vi.fn(async (url, init) => {
    const method = init?.method ?? 'GET'
    const body = init?.body ? JSON.parse(init.body) : undefined
    calls.push([method, url, body])
    if (url === '/api/me/tokens' && method === 'GET') {
      await gate
      return listStatus === 200 ? json(200, { tokens: list }) : json(listStatus, { code: 'x', message: 'x' })
    }
    if (url === '/api/me/tokens' && method === 'POST') return create(body, list)
    if (method === 'DELETE') return revoke(url, list)
    return json(404, { code: 'not_found', message: 'x' })
  })
  return calls
}

describe('API keys section', () => {
  beforeEach(() => document.body.replaceChildren())

  it('shows a loading line, then the keys with how they appear and when they were used', async () => {
    let release
    backend({ gate: new Promise((resolve) => (release = resolve)) })
    render(ApiKeys)
    await screen.findByText('Loading your API keys…')
    release()
    await screen.findByRole('table', { name: 'Your API keys' })
    expect(screen.getByText('Agent: Claude Code')).toBeTruthy() // the client by its display name
    expect(screen.queryByText('claude-code')).toBeNull()
    expect(screen.queryByRole('columnheader', { name: 'Client last seen' })).toBeNull()
    expect(screen.getByRole('columnheader', { name: 'Key' })).toBeTruthy()
    expect(screen.getByText('Never used')).toBeTruthy()
    expect(screen.getByText('No agent has connected yet')).toBeTruthy()
    expect(screen.getByRole('button', { name: 'Connect an agent' })).toBeTruthy()
  })

  it('says so when the keys cannot be loaded and loads them again on request', async () => {
    backend({ listStatus: 500 })
    render(ApiKeys)
    await screen.findByText("Couldn't load your API keys.")
    backend()
    await fireEvent.click(screen.getByRole('button', { name: 'Load keys again' }))
    await screen.findByRole('table')
  })

  it('has an empty state whose one primary opens the Connect an agent page', async () => {
    backend({ list: [] })
    render(ApiKeys)
    await screen.findByText('No API keys yet')
    expect(screen.queryByRole('table')).toBeNull()
    await fireEvent.click(screen.getByRole('button', { name: 'Connect an agent' }))
    expect(location.pathname).toBe('/profile/agents/connect')
    history.replaceState(null, '', '/')
  })

  it('revokes only after the inline confirm, and Cancel changes nothing', async () => {
    const calls = backend({
      revoke: (url, list) => {
        list.splice(list.findIndex((t) => url.endsWith(`/${t.id}`)), 1)
        return json(200, { ok: true })
      },
    })
    render(ApiKeys)
    await screen.findByRole('table')
    await fireEvent.click(screen.getByRole('button', { name: 'Revoke Codex' }))
    const strip = screen.getByRole('group')
    expect(
      within(strip).getByText('Agents using Codex stop working at once. Their past edits keep the key mark that names Codex.'),
    ).toBeTruthy()
    await fireEvent.click(within(strip).getByRole('button', { name: 'Cancel' }))
    expect(calls.some((c) => c[0] === 'DELETE')).toBe(false)

    await fireEvent.click(screen.getByRole('button', { name: 'Revoke Codex' }))
    await fireEvent.click(screen.getByRole('button', { name: 'Revoke key' }))
    await waitFor(() => expect(screen.queryByText('Codex', { selector: '.name' })).toBeNull())
    expect(calls.find((c) => c[0] === 'DELETE')[1]).toBe('/api/me/tokens/2')
    expect(screen.getByText('Claude Code', { selector: '.name' })).toBeTruthy()
  })

  it('keeps the key and says so when revoking fails', async () => {
    backend({ revoke: () => json(500, { code: 'x', message: 'x' }) })
    render(ApiKeys)
    await screen.findByRole('table')
    await fireEvent.click(screen.getByRole('button', { name: 'Revoke Codex' }))
    await fireEvent.click(screen.getByRole('button', { name: 'Revoke key' }))
    await screen.findByText('Key not revoked.')
    expect(screen.getByText('Codex', { selector: '.name' })).toBeTruthy()
  })
})

describe('Profile', () => {
  it('loads the API keys section after the page itself', async () => {
    session.status = 'loading'
    session.user = null
    const alice = { id: 1, username: 'alice', display_name: 'Alice', email: null, is_site_admin: false, must_change_password: false }
    globalThis.fetch = vi.fn(async (url) => {
      if (url === '/api/me') return json(200, { user: alice })
      if (url === '/api/me/tokens') return json(200, { tokens: [claude] })
      return json(404, { code: 'not_found', message: 'x' })
    })
    history.replaceState(null, '', '/profile')
    route.path = '/profile'
    render(App)
    await screen.findByRole('heading', { name: 'Profile' })
    await screen.findByRole('heading', { name: 'API keys' })
    await screen.findByText('Claude Code', { selector: '.name' })
  })
})
