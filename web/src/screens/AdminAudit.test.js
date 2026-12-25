import { describe, it, expect, beforeEach, vi } from 'vitest'
import { render, screen, fireEvent, waitFor, within } from '@testing-library/svelte'
import App from '../App.svelte'
import { route } from '../app/router.svelte.js'
import { session } from '../app/session.svelte.js'

const json = (status, body) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })

const admin = { id: 1, username: 'alice', display_name: 'Alice', is_site_admin: true }
const member = { id: 2, username: 'bob', display_name: 'Bob', is_site_admin: false }

const sampleSpaces = [{ key: 'eng', name: 'Engineering', description: '', role: 'admin' }]

const sampleEvents = [
  {
    id: 20,
    at: 1734200000,
    action: 'space.role_changed',
    actor: { username: 'alice', display_name: 'Alice Admin', via: 'web' },
    space: { key: 'eng', name: 'Engineering' },
    target: { type: 'space', id: 1, label: 'eng' },
    detail: { user: 'bob', before: 'viewer', after: 'editor' },
    ip: '198.51.100.7',
  },
  {
    id: 19,
    at: 1734190000,
    action: 'user.created',
    actor: { username: null, display_name: 'Command line', via: 'cli' },
    space: null,
    target: { type: 'user', id: 2, label: 'bob' },
    detail: { username: 'bob', site_admin: false },
    ip: 'Local',
  },
]

function visit(path) {
  history.replaceState(null, '', path)
  route.path = location.pathname
}

function as(user, handler) {
  session.status = 'in'
  session.user = user
  globalThis.fetch = vi.fn(async (url, init) => handler(url, init ?? {}) ?? json(404, { code: 'not_found', message: 'not found' }))
}

describe('Admin Audit log', () => {
  it('puts an agent key name on its own line and shows an unlabelled event code once', async () => {
    visit('/admin/audit')
    const event = {
      ...sampleEvents[0],
      action: 'comment.resolved',
      actor: { username: 'alice', display_name: 'Alice Admin', via: 'Claude Code (this PC)' },
    }
    as(admin, (url) => {
      if (url === '/api/spaces') return json(200, { spaces: sampleSpaces })
      if (url.startsWith('/api/admin/audit')) return json(200, { events: [event], next_cursor: null })
    })
    render(App)
    const table = await screen.findByRole('table', { name: 'Audit log' })
    const code = within(table).getAllByText('comment.resolved')
    expect(code).toHaveLength(1)
    const name = within(table).getByText('Alice Admin')
    // The compact key mark: the glyph, with the key's name in its accessible name and tooltip (D8).
    const key = within(table).getByRole('button', { name: /Claude Code \(this PC\)/ })
    expect(name.closest('.person').contains(key)).toBe(false)
    expect(name.closest('.actor').contains(key)).toBe(true)
  })

  beforeEach(() => visit('/admin/audit'))

  it('hides from non-admins without calling admin API', async () => {
    as(member, (url) => url === '/api/me' && json(200, { user: member }))
    render(App)
    expect(await screen.findByText("This page doesn't exist, or you don't have access to it.")).toBeTruthy()
    expect(globalThis.fetch.mock.calls.some(([u]) => String(u).startsWith('/api/admin'))).toBe(false)
  })

  it('shows loading after 300 ms, error with Try again, renders events, and expands before/after', async () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
    let attempt = 0
    as(admin, (url) => {
      if (url === '/api/spaces') return json(200, { spaces: sampleSpaces })
      if (!url.startsWith('/api/admin/audit')) return
      attempt++
      if (attempt === 1) return new Promise(() => {})
      if (attempt === 2) return json(500, { code: 'storage', message: 'x' })
      return json(200, { events: sampleEvents, next_cursor: null })
    })

    const first = render(App)
    await waitFor(() => expect(globalThis.fetch.mock.calls.some(([u]) => u.startsWith('/api/admin/audit'))).toBe(true))
    expect(screen.queryByText('Loading events…')).toBeNull()
    await vi.advanceTimersByTimeAsync(300)
    expect(screen.getByText('Loading events…')).toBeTruthy()
    vi.useRealTimers()
    first.unmount()

    render(App)
    expect(await screen.findByText(/Couldn't load events/)).toBeTruthy()
    await fireEvent.click(screen.getByRole('button', { name: 'Try again' }))

    const table = await screen.findByRole('table', { name: 'Audit log' })
    expect(within(table).getByText('Alice Admin')).toBeTruthy()
    expect(within(table).getByText('Command line')).toBeTruthy()
    expect(within(table).getByText('Local')).toBeTruthy()
    expect(screen.getByRole('link', { name: 'Audit log' }).getAttribute('aria-current')).toBe('page')

    await fireEvent.click(within(table).getByRole('button', { name: /Role changed/ }))
    const diff = screen.getByRole('table', { name: 'Before and after values' })
    expect(within(diff).getByText('role (bob)')).toBeTruthy()
    expect(within(diff).getByText(/viewer$/)).toBeTruthy()
    expect(within(diff).getByText(/editor$/)).toBeTruthy()
    expect(screen.getByText("That's every event.")).toBeTruthy()
  })

  it('combines filters (action, actor, space, from, to), clears filters, and paginates with Load older events', async () => {
    as(admin, (url) => {
      if (url === '/api/spaces') return json(200, { spaces: sampleSpaces })
      if (url === '/api/admin/audit') return json(200, { events: [sampleEvents[0]], next_cursor: 'a1_0000000000000014' })
      if (url === '/api/admin/audit?cursor=a1_0000000000000014') {
        return json(200, { events: [sampleEvents[1]], next_cursor: null })
      }
      if (url.startsWith('/api/admin/audit?')) return json(200, { events: [], next_cursor: null })
    })

    render(App)
    await screen.findByRole('table', { name: 'Audit log' })

    // Cursor pagination works.
    await fireEvent.click(screen.getByRole('button', { name: 'Load older events' }))
    expect(await screen.findByText('Command line')).toBeTruthy()
    expect(screen.queryByRole('button', { name: 'Load older events' })).toBeNull()

    // Combined filters.
    await fireEvent.change(screen.getByLabelText('Event'), { target: { value: 'space.' } })
    await fireEvent.change(screen.getByLabelText('Space'), { target: { value: 'eng' } })
    await fireEvent.change(screen.getByLabelText('From'), { target: { value: '2026-12-01' } })
    await fireEvent.change(screen.getByLabelText('To'), { target: { value: '2026-12-15' } })
    await fireEvent.input(screen.getByLabelText('Actor'), { target: { value: 'alice' } })

    await waitFor(() => {
      const calls = globalThis.fetch.mock.calls.map(([u]) => u)
      const hit = calls.find(
        (u) =>
          u.startsWith('/api/admin/audit?') &&
          u.includes('action=space.') &&
          u.includes('actor=alice') &&
          u.includes('space=eng') &&
          u.includes('from=') &&
          u.includes('to='),
      )
      expect(hit).toBeTruthy()
    })

    expect(await screen.findByText('No events match these filters.')).toBeTruthy()
    await fireEvent.click(screen.getAllByRole('button', { name: 'Clear filters' })[0])
    expect(await screen.findByRole('table', { name: 'Audit log' })).toBeTruthy()
  })
})

describe('Space settings Audit tab', () => {
  it('shows Audit log tab to space admins, loads /api/spaces/{key}/audit without Space column', async () => {
    visit('/s/eng/settings/audit')
    as(member, (url) => {
      if (url === '/api/spaces/eng') return json(200, { space: sampleSpaces[0] })
      if (url === '/api/spaces/eng/audit') return json(200, { events: [sampleEvents[0]], next_cursor: null })
    })

    render(App)
    expect(await screen.findByRole('link', { name: 'Audit log' })).toBeTruthy()
    const table = await screen.findByRole('table', { name: 'Audit log' })
    expect(within(table).getAllByRole('columnheader').map((h) => h.textContent)).toEqual([
      'When',
      'Actor',
      'Event',
      'Target',
      'Change',
      'IP address',
    ])
    expect(screen.queryByLabelText('Space')).toBeNull()
  })

  it('hides Audit log tab from non-admins and redirects /audit to read-only Details', async () => {
    visit('/s/eng/settings/audit')
    as(member, (url) => {
      if (url === '/api/spaces/eng') {
        return json(200, { space: { key: 'eng', name: 'Engineering', description: '', role: 'editor' } })
      }
    })

    render(App)
    expect(await screen.findByText('Only space admins can change these details.')).toBeTruthy()
    expect(screen.queryByRole('link', { name: 'Audit log' })).toBeNull()
    expect(globalThis.fetch.mock.calls.some(([u]) => String(u).endsWith('/audit'))).toBe(false)
  })
})
