import { describe, it, expect, beforeEach, vi } from 'vitest'
import { render, screen, fireEvent, waitFor, within } from '@testing-library/svelte'
import App from '../App.svelte'
import { route } from '../app/router.svelte.js'
import { session } from '../app/session.svelte.js'
import { clearToasts } from '../ui/toast.svelte.js'

const json = (status, body) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })

const admin = { id: 1, username: 'alice', display_name: 'Alice', is_site_admin: true }
const member = { id: 2, username: 'bob', display_name: 'Bob', is_site_admin: false }

const sampleDeleted = [
  {
    key: 'eng',
    name: 'Engineering',
    description: 'Core docs',
    deleted_by: 'Bob Builder',
    deleted_at: Math.floor(Date.now() / 1000) - 3600,
    page_count: 2,
  },
  {
    key: 'old-ops',
    name: 'Old Ops',
    description: '',
    deleted_by: null,
    deleted_at: Math.floor(Date.now() / 1000) - 86400,
    page_count: 1,
  },
]

function visit(path) {
  history.replaceState(null, '', path)
  route.path = location.pathname
}

function as(user, handler) {
  session.status = 'in'
  session.user = user
  globalThis.fetch = vi.fn(
    async (url, init) => handler(url, init ?? {}) ?? json(404, { code: 'not_found', message: 'not found' }),
  )
}

describe('Admin Deleted spaces access and navigation', () => {
  it('shows Deleted spaces in AdminNav for site admins and hides from non-admins', async () => {
    visit('/admin/users')
    as(admin, (url) => {
      if (url === '/api/admin/users') return json(200, { users: [], next_cursor: null })
    })
    const first = render(App)
    const link = await screen.findByRole('link', { name: 'Deleted spaces' })
    expect(link.getAttribute('href')).toBe('/admin/spaces')
    first.unmount()

    visit('/admin/spaces')
    as(member, (url) => url === '/api/me' && json(200, { user: member }))
    render(App)
    expect(await screen.findByText("This page doesn't exist, or you don't have access to it.")).toBeTruthy()
    expect(globalThis.fetch.mock.calls.some(([u]) => String(u).startsWith('/api/admin'))).toBe(false)
  })
})

describe('Admin Deleted spaces list and restore', () => {
  beforeEach(() => {
    clearToasts()
    visit('/admin/spaces')
  })

  it('shows loading after 300 ms, error with retry, empty state, and deleted spaces table', async () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
    let attempt = 0
    as(admin, (url) => {
      if (url !== '/api/admin/spaces/deleted') return
      attempt++
      if (attempt === 1) return new Promise(() => {})
      if (attempt === 2) return json(500, { code: 'storage', message: 'x' })
      if (attempt === 3) return json(200, { spaces: [] })
      return json(200, { spaces: sampleDeleted })
    })

    const first = render(App)
    await waitFor(() => expect(globalThis.fetch).toHaveBeenCalledTimes(1))
    expect(screen.queryByText('Loading deleted spaces…')).toBeNull()
    await vi.advanceTimersByTimeAsync(300)
    expect(screen.getByText('Loading deleted spaces…')).toBeTruthy()
    vi.useRealTimers()
    first.unmount()

    const second = render(App)
    expect(await screen.findByText("Couldn't load deleted spaces.")).toBeTruthy()
    await fireEvent.click(screen.getByRole('button', { name: 'Try again' }))
    expect(await screen.findByText('No deleted spaces.')).toBeTruthy()
    expect(
      screen.getByText('Spaces deleted by a space admin show up here until a site admin restores them.'),
    ).toBeTruthy()
    second.unmount()

    render(App)
    const table = await screen.findByRole('table', { name: 'Deleted spaces' })
    expect(within(table).getByText('Engineering', { selector: '.title' }).closest('td').getAttribute('data-label')).toBe('Space')
    expect(within(table).getByText('eng')).toBeTruthy()
    expect(within(table).getByText('2 pages')).toBeTruthy()
    expect(within(table).getByText('Bob Builder')).toBeTruthy()
    expect(within(table).getByText('1 page')).toBeTruthy()
    expect(within(table).getByText('Unknown')).toBeTruthy()
  })

  it('restores a deleted space, removes it from the list, and surfaces errors in FormAlert', async () => {
    let failRestore = true
    const calls = []
    as(admin, (url, init) => {
      calls.push([init.method ?? 'GET', url])
      if (url === '/api/admin/spaces/deleted' && (!init.method || init.method === 'GET')) {
        return json(200, { spaces: sampleDeleted })
      }
      if (url === '/api/admin/spaces/eng/restore' && init.method === 'POST') {
        return failRestore
          ? json(500, { code: 'storage', message: 'boom' })
          : json(200, { space: { key: 'eng', name: 'Engineering', description: 'Core docs', role: 'admin' } })
      }
    })

    render(App)
    const table = await screen.findByRole('table', { name: 'Deleted spaces' })

    // Failed restore keeps the row and shows FormAlert.
    await fireEvent.click(within(table).getByRole('button', { name: /Restore Engineering/ }))
    expect(await screen.findByText('Space not restored.')).toBeTruthy()
    expect(within(table).getByText('Engineering', { selector: '.title' })).toBeTruthy()

    // Successful restore removes the row and shows a toast.
    failRestore = false
    await fireEvent.click(within(table).getByRole('button', { name: /Restore Engineering/ }))
    await waitFor(() =>
      expect(calls.some((c) => c[0] === 'POST' && c[1] === '/api/admin/spaces/eng/restore')).toBe(true),
    )
    expect(await screen.findByText('Restored "Engineering".')).toBeTruthy()
    expect(within(table).queryByText('Engineering', { selector: '.title' })).toBeNull()
    expect(within(table).getByText('Old Ops', { selector: '.title' })).toBeTruthy()
  })
})
