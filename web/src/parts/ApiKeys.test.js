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
    render(ApiKeys, { person: 'Alex' })
    await screen.findByText('Loading your API keys…')
    release()
    await screen.findByRole('table', { name: 'Your API keys' })
    expect(screen.getByText('Edits show via Claude Code')).toBeTruthy()
    expect(screen.getByText('claude-code')).toBeTruthy()
    expect(screen.getByText('Never used')).toBeTruthy()
    expect(screen.getByText('None yet')).toBeTruthy()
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

  it('has an empty state whose one primary opens the create dialog', async () => {
    backend({ list: [] })
    render(ApiKeys)
    await screen.findByText('No API keys yet')
    expect(screen.queryByRole('table')).toBeNull()
    await fireEvent.click(screen.getByRole('button', { name: 'Connect an agent' }))
    expect(screen.getByRole('dialog')).toBeTruthy()
  })

  it('creates a key, shows the secret once with the via line, then refreshes the list', async () => {
    const list = []
    const calls = backend({
      list,
      create: (body) => {
        const token = { id: 7, name: body.name, created_at: now, last_used_at: null, client_last_seen: null }
        list.push(token)
        return json(201, { token, secret: 'trib_' + 'ab'.repeat(32) })
      },
    })
    render(ApiKeys, { person: 'Alex' })
    await fireEvent.click(await screen.findByRole('button', { name: 'Connect an agent' }))
    expect(screen.getByText(/Everyone who can see your edits sees it/)).toBeTruthy()

    await fireEvent.click(screen.getByRole('button', { name: 'Create key' }))
    expect(screen.getByText('Enter a name for the key.')).toBeTruthy()

    await fireEvent.input(screen.getByLabelText('Key name'), { target: { value: '  Claude Code ' } })
    await fireEvent.click(screen.getByRole('button', { name: 'Create key' }))
    await screen.findByText('trib_' + 'ab'.repeat(32))
    expect(screen.getByText("Copy it now. You won't see this key again.")).toBeTruthy()
    expect(screen.getByText('Edits made with this key show as "Alex · via Claude Code".')).toBeTruthy()
    expect(calls.find((c) => c[0] === 'POST')[2]).toEqual({ name: 'Claude Code' })

    await fireEvent.click(screen.getByRole('button', { name: 'Done' }))
    await screen.findByRole('table')
    expect(screen.queryByText(/trib_/)).toBeNull()
    expect(screen.getByText('Edits show via Claude Code')).toBeTruthy()
  })

  it('shows the server message under the name when it is taken, and keeps the name', async () => {
    backend({
      list: [claude],
      create: () => json(422, { code: 'invalid', message: 'You already have a key with that name. Choose another name.' }),
    })
    render(ApiKeys)
    await fireEvent.click(await screen.findByRole('button', { name: 'Connect an agent' }))
    await fireEvent.input(screen.getByLabelText('Key name'), { target: { value: 'claude code' } })
    await fireEvent.click(screen.getByRole('button', { name: 'Create key' }))
    await screen.findByText('You already have a key with that name. Choose another name.')
    expect(screen.getByLabelText('Key name').value).toBe('claude code')
  })

  it('keeps the name and says so when the key could not be created', async () => {
    backend({ list: [], create: () => json(500, { code: 'x', message: 'x' }) })
    render(ApiKeys)
    await fireEvent.click(await screen.findByRole('button', { name: 'Connect an agent' }))
    await fireEvent.input(screen.getByLabelText('Key name'), { target: { value: 'Codex' } })
    await fireEvent.click(screen.getByRole('button', { name: 'Create key' }))
    await screen.findByText('Key not created.')
    expect(screen.getByLabelText('Key name').value).toBe('Codex')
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
      within(strip).getByText('Agents using Codex stop working at once. Pages they edited keep the "via Codex" label.'),
    ).toBeTruthy()
    await fireEvent.click(within(strip).getByRole('button', { name: 'Cancel' }))
    expect(calls.some((c) => c[0] === 'DELETE')).toBe(false)

    await fireEvent.click(screen.getByRole('button', { name: 'Revoke Codex' }))
    await fireEvent.click(screen.getByRole('button', { name: 'Revoke key' }))
    await waitFor(() => expect(screen.queryByText('Edits show via Codex')).toBeNull())
    expect(calls.find((c) => c[0] === 'DELETE')[1]).toBe('/api/me/tokens/2')
    expect(screen.getByText('Edits show via Claude Code')).toBeTruthy()
  })

  it('keeps the key and says so when revoking fails', async () => {
    backend({ revoke: () => json(500, { code: 'x', message: 'x' }) })
    render(ApiKeys)
    await screen.findByRole('table')
    await fireEvent.click(screen.getByRole('button', { name: 'Revoke Codex' }))
    await fireEvent.click(screen.getByRole('button', { name: 'Revoke key' }))
    await screen.findByText('Key not revoked.')
    expect(screen.getByText('Edits show via Codex')).toBeTruthy()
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
    await screen.findByText('Edits show via Claude Code')
  })
})
