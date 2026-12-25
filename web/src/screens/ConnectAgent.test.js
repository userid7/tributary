import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { render, screen, fireEvent, cleanup } from '@testing-library/svelte'
import ConnectAgent from './ConnectAgent.svelte'
import { clients, promptFor, clientName } from '../app/strings/connect.js'
import { session } from '../app/session.svelte.js'

const json = (status, body) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })
const SECRET = 'trib_' + 'ab'.repeat(32)
const ORIGIN = location.origin

// A backend for the two token calls. `row` is what GET /api/me/tokens returns for the new key (null: revoked).
function backend({ create, row = { id: 7, name: 'Claude Code', last_used_at: null, client_last_seen: null }, listOk = true } = {}) {
  const state = { row, listOk, posts: [], lists: 0 }
  globalThis.fetch = vi.fn(async (url, init) => {
    if (init?.method === 'POST') {
      state.posts.push(JSON.parse(init.body))
      return create ? create(JSON.parse(init.body)) : json(201, { token: { id: 7, name: JSON.parse(init.body).name }, secret: SECRET })
    }
    state.lists += 1
    return state.listOk ? json(200, { tokens: state.row ? [state.row] : [] }) : json(500, { code: 'x', message: 'x' })
  })
  return state
}

async function createKey(name) {
  if (name !== undefined) await fireEvent.input(screen.getByLabelText('Key name'), { target: { value: name } })
  await fireEvent.click(screen.getByRole('button', { name: 'Create key' }))
  await screen.findByText(SECRET)
}
const tick = async (ms) => {
  await vi.advanceTimersByTimeAsync(ms)
}

describe('Connect an agent', () => {
  beforeEach(() => {
    session.user = { display_name: 'Alex' }
    session.status = 'in'
  })
  afterEach(() => {
    vi.useRealTimers()
    cleanup()
  })

  it('step 1 and 2: every client is offered, the name follows the pick, and the warning is visible text', () => {
    backend()
    render(ConnectAgent)
    const names = clients.map((c) => c.name)
    expect(names).toEqual(['Claude Code', 'Claude Desktop', 'Codex', 'Antigravity', 'T3 Code', 'Cursor', 'Other MCP client'])
    for (const n of names) expect(screen.getByRole('radio', { name: n })).toBeTruthy()
    expect(screen.getByLabelText('Key name').value).toBe('Claude Code')
    expect(screen.getByText(/sees it in the key mark: "Made by <key name> with Alex's API key"/)).toBeTruthy()
    expect(screen.getByText('Attach files to pages')).toBeTruthy()
    for (const line of ['Link tickets to each other', 'Run sprints: create, start and complete them', 'Restore an older version of a page or ticket'])
      expect(screen.getByText(line)).toBeTruthy()
    expect(screen.queryByText('Upload files')).toBeNull()
    expect(screen.getByText('Same permissions as you, never more.')).toBeTruthy()
  })

  it('picking an agent changes the default name', async () => {
    backend()
    render(ConnectAgent)
    await fireEvent.click(screen.getByRole('radio', { name: 'Codex' }))
    expect(screen.getByLabelText('Key name').value).toBe('Codex')
  })

  it('checks the name before creating, and shows the server message inline for a taken name', async () => {
    backend({ create: () => json(422, { code: 'invalid', message: 'You already have a key with that name. Choose another name.' }) })
    render(ConnectAgent)
    await fireEvent.input(screen.getByLabelText('Key name'), { target: { value: '  ' } })
    await fireEvent.click(screen.getByRole('button', { name: 'Create key' }))
    expect(screen.getByText('Enter a name for the key.')).toBeTruthy()
    await fireEvent.input(screen.getByLabelText('Key name'), { target: { value: 'x'.repeat(61) } })
    await fireEvent.click(screen.getByRole('button', { name: 'Create key' }))
    expect(screen.getByText('The name can be at most 60 characters.')).toBeTruthy()
    await fireEvent.input(screen.getByLabelText('Key name'), { target: { value: 'claude code' } })
    await fireEvent.click(screen.getByRole('button', { name: 'Create key' }))
    await screen.findByText('You already have a key with that name. Choose another name.')
    expect(screen.getByLabelText('Key name').value).toBe('claude code')
  })

  it('keeps the choices and says so when the key cannot be created', async () => {
    backend({ create: () => json(500, { code: 'x', message: 'x' }) })
    render(ConnectAgent)
    await fireEvent.click(screen.getByRole('button', { name: 'Create key' }))
    await screen.findByText('Key not created.')
    expect(screen.getByLabelText('Key name').value).toBe('Claude Code')
  })

  it('step 3: shows the key once, the via line, and the exact command with this server and the key', async () => {
    const state = backend()
    render(ConnectAgent)
    await createKey('  My laptop ')
    expect(state.posts).toEqual([{ name: 'My laptop' }])
    expect(screen.getByText('Edits made with this key show the key mark: "Made by My laptop with Alex\'s API key".')).toBeTruthy()
    expect(screen.getByText(`claude mcp add --transport http --scope user trib ${ORIGIN}/mcp --header "Authorization: Bearer ${SECRET}"`)).toBeTruthy()
    // the key's own copy button and the setup copy button both say it is shown once
    expect(screen.getAllByText("Copy it now. You won't see this key again.")).toHaveLength(2)
    expect(screen.getByRole('radio', { name: 'Codex' }).disabled).toBe(true)
  })

  it('copy buttons put the setup text and the prompt on the clipboard', async () => {
    backend()
    const writeText = vi.fn(async () => {})
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true })
    render(ConnectAgent)
    await createKey()
    await fireEvent.click(screen.getByRole('button', { name: 'Copy key' }))
    expect(writeText).toHaveBeenLastCalledWith(SECRET)
    await fireEvent.click(screen.getByRole('button', { name: 'Copy' }))
    expect(writeText.mock.lastCall[0]).toContain('claude mcp add --transport http')
    await fireEvent.click(screen.getByRole('tab', { name: 'Prompt' }))
    await fireEvent.click(screen.getByRole('button', { name: 'Copy' }))
    const prompt = writeText.mock.lastCall[0]
    expect(prompt).toBe(promptFor(ORIGIN, SECRET))
    expect(prompt).toContain('list_spaces')
    expect(prompt).toContain(`${ORIGIN}/SKILL.md`)
  })

  it('has real text for every client, with the url and key filled in and no placeholder left', () => {
    for (const c of clients) {
      const all = c.snippets('https://wiki.example.com', 'trib_KEY')
      expect(all.map((s) => s.text).join('\n')).toContain('trib_KEY') // the Codex file form keeps it in the environment
      for (const s of all) {
        expect(s.text).toContain('https://wiki.example.com/mcp')
        expect(s.text).not.toMatch(/<url>|<key>|undefined/)
      }
    }
    const text = (id) => clients.find((c) => c.id === id).snippets('U', 'K').map((s) => s.text).join('\n')
    expect(text('codex')).toContain('codex mcp add trib --url U/mcp --bearer-token-env-var TRIB_TOKEN')
    expect(text('codex')).toContain('[mcp_servers.trib]')
    expect(text('antigravity')).toContain('agy mcp add --type http -H "Authorization: Bearer K" trib U/mcp')
    expect(text('antigravity')).toContain('serverUrl')
    expect(text('claude-desktop')).toContain('mcp-remote')
    expect(text('cursor')).toContain('"url": "U/mcp"')
    expect(text('other')).toContain('Streamable HTTP')
  })

  it('Claude Desktop gets the config route instead of a prompt', async () => {
    backend()
    render(ConnectAgent)
    await fireEvent.click(screen.getByRole('radio', { name: 'Claude Desktop' }))
    await createKey()
    expect(screen.getByText(/mcp-remote/, { selector: 'pre' })).toBeTruthy()
    await fireEvent.click(screen.getByRole('tab', { name: 'Prompt' }))
    expect(screen.getByText("Claude Desktop can't configure itself from a prompt.")).toBeTruthy()
    await fireEvent.click(screen.getByRole('button', { name: 'Show the config' }))
    expect(screen.getByRole('tab', { name: 'Setup' }).getAttribute('aria-selected')).toBe('true')
  })

  it('step 4: waits, polls every 5 seconds, and says which client made the first call', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true })
    const state = backend()
    render(ConnectAgent)
    await createKey()
    expect(screen.getByText('Waiting for the first call from Claude Code. Leave this page open; it checks every 5 seconds.')).toBeTruthy()
    await tick(4900)
    expect(state.lists).toBe(0)
    await tick(200)
    expect(state.lists).toBe(1)
    state.row = { id: 7, name: 'Claude Code', last_used_at: 100, client_last_seen: 'claude-code' }
    await tick(5000)
    await screen.findByText('Connected: Claude Code made its first call.')
    const before = state.lists
    await tick(20000)
    expect(state.lists).toBe(before)
  })

  it('shows an unknown client as it announced itself, and mcp-remote as is', () => {
    expect(clientName('some-client')).toBe('some-client')
    expect(clientName('mcp-remote')).toBe('mcp-remote')
    expect(clientName('codex-mcp-client')).toBe('Codex')
  })

  it('after 2 minutes lists the four causes and keeps checking', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true })
    const state = backend()
    render(ConnectAgent)
    await createKey()
    await tick(119000)
    expect(screen.queryByText('Still checking')).toBeNull()
    await tick(2000)
    expect(screen.getByText('Still checking')).toBeTruthy()
    for (const cause of ['The agent has not loaded the server.', 'The URL is wrong.', "The agent's machine can't reach this server.", 'The key was pasted wrong.'])
      expect(screen.getByText(cause)).toBeTruthy()
    const before = state.lists
    state.row = { id: 7, name: 'Claude Code', last_used_at: 100, client_last_seen: null }
    await tick(5000)
    expect(state.lists).toBeGreaterThan(before)
    await screen.findByText('Connected: your agent made its first call.')
  })

  it('says the check failed while polling fails, and recovers when it works again', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true })
    const state = backend({ listOk: false })
    render(ConnectAgent)
    await createKey()
    await tick(5100)
    await screen.findByText(/this page lost touch with the wiki. It tries again every 5 seconds./)
    state.listOk = true
    await tick(5000)
    await vi.waitFor(() => expect(screen.queryByText(/lost touch/)).toBeNull())
  })

  it('says the key was revoked, and Start again returns to the name step', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true })
    backend({ row: null })
    render(ConnectAgent)
    await createKey()
    await tick(5100)
    await screen.findByText('Key revoked.')
    await fireEvent.click(screen.getByRole('button', { name: 'Start again' }))
    expect(screen.getByRole('button', { name: 'Create key' })).toBeTruthy()
    expect(screen.queryByText(SECRET)).toBeNull()
  })

  it('stops polling when the page is left', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true })
    const state = backend()
    const { unmount } = render(ConnectAgent)
    await createKey()
    await tick(5100)
    const before = state.lists
    unmount()
    await tick(30000)
    expect(state.lists).toBe(before)
  })
})
