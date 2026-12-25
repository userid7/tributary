import { describe, it, expect, beforeEach, vi } from 'vitest'
import { render, screen, fireEvent, waitFor, within } from '@testing-library/svelte'
import App from '../App.svelte'
import { route } from '../app/router.svelte.js'
import { session } from '../app/session.svelte.js'

const json = (status, body) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })

const admin = { id: 1, username: 'alice', display_name: 'Alice', is_site_admin: true }
const member = { id: 2, username: 'bob', display_name: 'Bob', is_site_admin: false }

const sampleGroups = [
  { id: 1, name: 'Platform', description: 'Core infrastructure', created_at: 100, member_count: 2 },
  { id: 2, name: 'Readers', description: '', created_at: 110, member_count: 1 },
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

describe('Admin Groups access and navigation', () => {
  it('shows Groups in AdminNav for site admins and hides from non-admins', async () => {
    visit('/admin/users')
    as(admin, (url) => {
      if (url === '/api/admin/users') return json(200, { users: [], next_cursor: null })
    })
    const first = render(App)
    const link = await screen.findByRole('link', { name: 'Groups' })
    expect(link.getAttribute('href')).toBe('/admin/groups')
    first.unmount()

    visit('/admin/groups')
    as(member, (url) => url === '/api/me' && json(200, { user: member }))
    render(App)
    expect(await screen.findByText("This page doesn't exist, or you don't have access to it.")).toBeTruthy()
    expect(globalThis.fetch.mock.calls.some(([u]) => String(u).startsWith('/api/admin'))).toBe(false)
  })
})

describe('Admin Groups list and create', () => {
  beforeEach(() => visit('/admin/groups'))

  it('focuses the header Create group after the first group replaces the empty state', async () => {
    let groups = []
    as(admin, (url, init) => {
      if (url === '/api/admin/groups' && init.method === 'POST') {
        groups = [sampleGroups[0]]
        return json(201, { group: sampleGroups[0] })
      }
      if (url === '/api/admin/groups') return json(200, { groups })
    })
    render(App)
    const first = await screen.findByRole('button', { name: 'Create the first group' })
    first.focus()
    await fireEvent.click(first)
    const dialog = await screen.findByRole('dialog')
    await fireEvent.input(within(dialog).getByLabelText('Name'), { target: { value: 'Platform' } })
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Create group' }))
    await screen.findByRole('table', { name: 'Groups' })
    await waitFor(() => expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Create group' })))
  })

  it('shows loading after 300 ms, error with retry, empty state, and groups table', async () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
    let attempt = 0
    as(admin, (url) => {
      if (url !== '/api/admin/groups') return
      attempt++
      if (attempt === 1) return new Promise(() => {})
      if (attempt === 2) return json(500, { code: 'storage', message: 'x' })
      if (attempt === 3) return json(200, { groups: [] })
      return json(200, { groups: sampleGroups })
    })
    const first = render(App)
    await waitFor(() => expect(globalThis.fetch).toHaveBeenCalledTimes(1))
    expect(screen.queryByText('Loading groups…')).toBeNull()
    await vi.advanceTimersByTimeAsync(300)
    expect(screen.getByText('Loading groups…')).toBeTruthy()
    vi.useRealTimers()
    first.unmount()

    const second = render(App)
    expect(await screen.findByText(/Couldn't load groups/)).toBeTruthy()
    await fireEvent.click(screen.getByRole('button', { name: 'Try again' }))
    expect(await screen.findByText('No groups yet.')).toBeTruthy()
    // One primary on the empty screen: no header button (DESIGN 7.1 S1).
    expect(screen.getByRole('button', { name: 'Create the first group' })).toBeTruthy()
    expect(screen.queryByRole('button', { name: 'Create group' })).toBeNull()
    second.unmount()

    render(App)
    const table = await screen.findByRole('table', { name: 'Groups' })
    const rows = within(table).getAllByRole('row')
    expect(rows).toHaveLength(3)
    expect(within(rows[1]).getByRole('link', { name: 'Platform' }).getAttribute('href')).toBe('/admin/groups/1')
    expect(rows[1].textContent).toContain('Core infrastructure')
    expect(rows[1].textContent).toContain('2')
    expect(rows[2].textContent).toContain('No description')
  })

  it('validates group name, shows duplicate 422, and creates a group', async () => {
    let groups = [sampleGroups[0]]
    as(admin, (url, init) => {
      if (url === '/api/admin/groups' && (!init.method || init.method === 'GET')) {
        return json(200, { groups })
      }
      if (url === '/api/admin/groups' && init.method === 'POST') {
        const body = JSON.parse(init.body)
        if (body.name.toLowerCase() === 'platform') {
          return json(422, { code: 'invalid', message: 'A group with that name already exists.' })
        }
        const created = { id: 3, name: body.name, description: body.description ?? '', created_at: 200, member_count: 0 }
        groups = [...groups, created]
        return json(201, { group: created })
      }
    })

    render(App)
    await screen.findByRole('table', { name: 'Groups' })
    await fireEvent.click(screen.getByRole('button', { name: 'Create group' }))
    const dialog = await screen.findByRole('dialog', { name: 'Create a group' })

    // Blank name fails client-side.
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Create group' }))
    expect(within(dialog).getByText('Enter a name for the group.')).toBeTruthy()
    expect(globalThis.fetch.mock.calls.filter(([, i]) => i?.method === 'POST')).toHaveLength(0)

    // Duplicate ignoring case shows server 422.
    await fireEvent.input(within(dialog).getByLabelText('Name'), { target: { value: 'platform' } })
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Create group' }))
    expect(await within(dialog).findByText('A group with that name already exists.')).toBeTruthy()

    // Valid creation closes dialog and refreshes table.
    await fireEvent.input(within(dialog).getByLabelText('Name'), { target: { value: 'Security' } })
    await fireEvent.input(within(dialog).getByLabelText('Description'), { target: { value: 'AppSec' } })
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Create group' }))
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())
    expect(await screen.findByRole('link', { name: 'Security' })).toBeTruthy()
  })
})

describe('Admin Group detail', () => {
  it('renames, adds and removes members, and deletes via ConfirmDialog', async () => {
    visit('/admin/groups/1')
    let group = { id: 1, name: 'Platform', description: 'Core infrastructure', created_at: 100, member_count: 1 }
    let members = [{ id: 2, username: 'bob', display_name: 'Bob Builder', status: 'active' }]
    const spaces = [{ key: 'eng', name: 'Engineering', role: 'editor' }]
    let deleted = false

    as(admin, (url, init) => {
      if (url === '/api/admin/groups' && (!init.method || init.method === 'GET')) {
        return json(200, { groups: deleted ? [] : [group] })
      }
      if (url === '/api/admin/groups/1' && (!init.method || init.method === 'GET')) {
        return json(200, { group, members, spaces })
      }
      if (url === '/api/admin/groups/1' && init.method === 'PATCH') {
        const body = JSON.parse(init.body)
        if (body.name.toLowerCase() === 'readers') {
          return json(422, { code: 'invalid', message: 'A group with that name already exists.' })
        }
        group = { ...group, name: body.name }
        return json(200, { group })
      }
      if (url.startsWith('/api/people?q=car')) {
        return json(200, { people: [{ username: 'carol', display_name: 'Carol Chen' }] })
      }
      if (url.startsWith('/api/people?')) return json(200, { people: [] })
      if (url === '/api/admin/groups/1/members' && init.method === 'PUT') {
        const body = JSON.parse(init.body)
        if (body.username === 'nobody') {
          return json(422, { code: 'invalid', message: 'No active user has that username.' })
        }
        members = [...members, { id: 3, username: body.username, display_name: 'Carol Chen', status: 'active' }]
        group = { ...group, member_count: members.length }
        return json(200, { ok: true })
      }
      if (url === '/api/admin/groups/1/members/bob' && init.method === 'DELETE') {
        members = members.filter((m) => m.username !== 'bob')
        group = { ...group, member_count: members.length }
        return json(200, { ok: true })
      }
      if (url === '/api/admin/groups/1' && init.method === 'DELETE') {
        deleted = true
        return json(200, { ok: true })
      }
    })

    render(App)
    expect(await screen.findByRole('heading', { name: 'Platform' })).toBeTruthy()
    expect(screen.getByRole('link', { name: 'Engineering' }).getAttribute('href')).toBe('/s/eng')
    expect(screen.getByRole('link', { name: 'Bob Builder' }).getAttribute('href')).toBe('/admin/users/bob')

    // Rename validation and duplicate 422, then valid rename.
    await fireEvent.input(screen.getByLabelText('Name'), { target: { value: 'Readers' } })
    await fireEvent.click(screen.getByRole('button', { name: 'Rename group' }))
    expect(await screen.findByText('A group with that name already exists.')).toBeTruthy()

    await fireEvent.input(screen.getByLabelText('Name'), { target: { value: 'Platform Core' } })
    await fireEvent.click(screen.getByRole('button', { name: 'Rename group' }))
    expect(await screen.findByRole('heading', { name: 'Platform Core' })).toBeTruthy()

    // Add member: unknown user shows 422 under field; valid user adds row.
    await fireEvent.input(await screen.findByLabelText('Username'), { target: { value: 'nobody' } })
    await fireEvent.click(screen.getByRole('button', { name: 'Add member' }))
    expect(await screen.findByText('No active user has that username.')).toBeTruthy()

    // Typing a few letters offers people; picking one fills the exact username.
    await fireEvent.input(screen.getByLabelText('Username'), { target: { value: 'car' } })
    await fireEvent.click(await screen.findByRole('option', { name: /Carol Chen/ }))
    expect(screen.getByLabelText('Username').value).toBe('carol')
    const add = screen.getByRole('button', { name: 'Add member' })
    add.focus()
    await fireEvent.click(add)
    add.disabled = false
    add.blur() // a browser drops focus when the busy button disables; happy-dom does not
    expect(await screen.findByRole('link', { name: 'Carol Chen' })).toBeTruthy()
    // The add field is ready for the next person (F4).
    await waitFor(() => expect(document.activeElement).toBe(screen.getByLabelText('Username')))

    // Remove member asks inline confirm first.
    const table = screen.getByRole('table', { name: 'Members' })
    within(table).getByRole('button', { name: 'Remove Bob Builder' }).focus()
    await fireEvent.click(within(table).getByRole('button', { name: 'Remove Bob Builder' }))
    expect(await screen.findByText(/Remove Bob Builder from Platform Core\?/)).toBeTruthy()
    await fireEvent.click(screen.getByRole('button', { name: 'Remove member' }))
    await waitFor(() => expect(screen.queryByRole('link', { name: 'Bob Builder' })).toBeNull())
    await waitFor(() => expect(document.activeElement).toBe(screen.getByRole('heading', { name: 'Members' })))

    // Delete group uses ConfirmDialog and navigates to /admin/groups.
    await fireEvent.click(screen.getByRole('button', { name: 'Delete group' }))
    const dialog = await screen.findByRole('dialog', { name: 'Delete group' })
    expect(within(dialog).getByText(/Space roles given to this group stop counting at once/)).toBeTruthy()
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Delete group' }))
    expect(await screen.findByText('No groups yet.')).toBeTruthy()
    expect(location.pathname).toBe('/admin/groups')
  })
})
