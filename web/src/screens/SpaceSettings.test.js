import { describe, it, expect, beforeEach, vi } from 'vitest'
import { render, screen, fireEvent, waitFor, within } from '@testing-library/svelte'
import App from '../App.svelte'
import { route } from '../app/router.svelte.js'
import { session } from '../app/session.svelte.js'
import { clearToasts } from '../ui/toast.svelte.js'

const json = (status, body) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })
const alice = { id: 1, username: 'alice', display_name: 'Alice', is_site_admin: false }

function visit(path) {
  history.replaceState(null, '', path)
  route.path = location.pathname
}

function as(handler) {
  session.status = 'in'
  session.user = alice
  globalThis.fetch = vi.fn(async (url, init) => handler(url, init ?? {}) ?? json(404, { code: 'not_found', message: 'x' }))
}

const view = (role) => ({ key: 'eng', name: 'Engineering', description: 'How we build.', role })
const people = [
  { username: 'alice', display_name: 'Alice', role: 'admin', direct: 'admin', groups: [] },
  { username: 'bob', display_name: 'Bob', role: 'editor', direct: 'viewer', groups: [{ name: 'Platform', role: 'editor' }] },
  { username: 'cy', display_name: 'Cy', role: 'viewer', direct: null, groups: [{ name: 'Readers', role: 'viewer' }] },
]

// A server that remembers: the space, the member list, and space groups.
function server({ role = 'admin', members = people, groups = [], availableGroups = [] } = {}) {
  const state = {
    space: view(role),
    members: structuredClone(members),
    groups: structuredClone(groups),
    availableGroups: structuredClone(availableGroups),
    calls: [],
  }
  as((url, init) => {
    state.calls.push([init.method ?? 'GET', url, init.body ? JSON.parse(init.body) : undefined])
    if (url === '/api/spaces/eng' && init.method === 'GET') return json(200, { space: state.space })
    if (url === '/api/spaces/eng/tree') return json(200, { pages: [] })
    if (url === '/api/spaces/eng' && init.method === 'PATCH') {
      const b = JSON.parse(init.body)
      state.space = { ...state.space, ...b }
      return json(200, { space: state.space })
    }
    if (url.startsWith('/api/people?q=dan')) return json(200, { people: [{ username: 'dana', display_name: 'Dana Whitfield' }] })
    if (url === '/api/spaces/eng/members' && init.method === 'GET') return json(200, { members: state.members })
    if (url === '/api/spaces/eng/groups' && init.method === 'GET') {
      return json(200, { groups: state.groups, available_groups: state.availableGroups })
    }
    if (url.startsWith('/api/spaces/eng/members/') && init.method !== 'GET') return state.change?.(url, init) ?? json(200, { ok: true })
    if (url.startsWith('/api/spaces/eng/groups/') && init.method !== 'GET') return state.change?.(url, init) ?? json(200, { ok: true })
  })
  return state
}

describe('Space settings', () => {
  beforeEach(() => visit('/s/eng/settings'))

  it('a space admin edits the name and description, and the change is sent and shown', async () => {
    const s = server()
    render(App)
    const name = await screen.findByLabelText('Name')
    expect(screen.getByLabelText('Key').textContent).toContain('eng')
    await fireEvent.input(name, { target: { value: 'Platform' } })
    await fireEvent.input(screen.getByLabelText('Description'), { target: { value: 'Plumbing' } })
    await fireEvent.click(screen.getByRole('button', { name: 'Save details' }))
    await waitFor(() => expect(s.calls.some((c) => c[0] === 'PATCH')).toBe(true))
    expect(s.calls.find((c) => c[0] === 'PATCH')[2]).toEqual({ name: 'Platform', description: 'Plumbing' })
    expect(await screen.findByText('Details saved.')).toBeTruthy()
  })

  it('refuses a blank name without calling the server and shows the server message otherwise', async () => {
    const s = server()
    render(App)
    await fireEvent.input(await screen.findByLabelText('Name'), { target: { value: ' ' } })
    await fireEvent.click(screen.getByRole('button', { name: 'Save details' }))
    expect(screen.getByText('Enter a name for the space.')).toBeTruthy()
    expect(s.calls.some((c) => c[0] === 'PATCH')).toBe(false)
  })

  it('a failed save shows the form alert and keeps the typed values', async () => {
    const s = server()
    const base = globalThis.fetch
    globalThis.fetch = vi.fn(async (url, init) => (init?.method === 'PATCH' ? json(422, { code: 'invalid', message: 'The name can be at most 80 characters.' }) : base(url, init)))
    render(App)
    await fireEvent.input(await screen.findByLabelText('Name'), { target: { value: 'Platform' } })
    await fireEvent.click(screen.getByRole('button', { name: 'Save details' }))
    expect(await screen.findByText('Details not saved.')).toBeTruthy()
    expect(screen.getByText('The name can be at most 80 characters.')).toBeTruthy()
    expect(screen.getByLabelText('Name').value).toBe('Platform')
    expect(s.calls.some((c) => c[0] === 'PATCH')).toBe(false)
  })

  it('non-admins get no inputs, no save button and no Members tab: controls are hidden, not disabled', async () => {
    for (const role of ['viewer', 'editor']) {
      server({ role })
      const r = render(App)
      expect(await screen.findByRole('heading', { name: 'Space settings' })).toBeTruthy()
      expect(screen.getByText('Only space admins can change these details.')).toBeTruthy()
      expect(screen.queryByLabelText('Name', { selector: 'input' })).toBeNull()
      expect(screen.queryByRole('button', { name: 'Save details' })).toBeNull()
      expect(screen.queryByRole('link', { name: 'Members and roles' })).toBeNull()
      expect(screen.queryByRole('link', { name: 'Trash' })).toBeNull()
      r.unmount()
    }
  })

  it('a non-admin who opens the members address lands on the read-only details and never asks for members', async () => {
    visit('/s/eng/settings/members')
    const s = server({ role: 'editor' })
    render(App)
    expect(await screen.findByText('Only space admins can change these details.')).toBeTruthy()
    expect(s.calls.some((c) => c[1].endsWith('/members'))).toBe(false)
  })

  it('a space you cannot see says only that it does not exist or you have no access', async () => {
    as((url) => url === '/api/spaces/eng' && json(404, { code: 'not_found', message: 'x' }))
    render(App)
    expect(await screen.findByText("This page doesn't exist, or you don't have access to it.")).toBeTruthy()
    expect(screen.queryByRole('heading', { name: 'Space settings' })).toBeNull()
    expect(screen.queryByText(/forbidden|permission|admin/i)).toBeNull()
  })

  it('the space page offers Space settings to admins only', async () => {
    visit('/s/eng')
    server({ role: 'admin' })
    const r = render(App)
    expect(await screen.findByRole('link', { name: 'Space settings' })).toBeTruthy()
    r.unmount()
    server({ role: 'editor' })
    render(App)
    await screen.findByRole('heading', { name: 'Engineering' })
    expect(screen.queryByRole('link', { name: 'Space settings' })).toBeNull()
  })
})

describe('Space settings header', () => {
  beforeEach(() => visit('/s/eng/settings'))

  it('has the same header as every other screen: Administration shows for site admins only', async () => {
    server({ role: 'admin' })
    const r = render(App)
    await screen.findByRole('heading', { name: 'Space settings' })
    await fireEvent.click(await screen.findByRole('button', { name: 'Account menu, Alice' }))
    expect(screen.queryByRole('link', { name: 'Administration' })).toBeNull()
    // The sidebar stays in settings, and there is no Back link (DESIGN 7.1 D7).
    expect(await screen.findByRole('complementary', { name: 'Pages' })).toBeTruthy()
    expect(screen.queryByRole('link', { name: /^Back to/ })).toBeNull()
    r.unmount()
    server({ role: 'admin' })
    session.user = { ...alice, is_site_admin: true }
    render(App)
    await screen.findByRole('heading', { name: 'Space settings' })
    await fireEvent.click(await screen.findByRole('button', { name: /^Account menu/ }))
    expect(screen.getByRole('link', { name: 'Administration' }).getAttribute('href')).toBe('/admin/users')
  })
})

describe('Space members', () => {
  beforeEach(() => {
    clearToasts()
    visit('/s/eng/settings/members')
  })

  it('lists everyone with their effective role and every grant, group-only rows have no role control', async () => {
    server()
    render(App)
    const table = await screen.findByRole('table', { name: 'Members and roles' })
    expect(within(table).getByText('editor through group Platform, viewer directly')).toBeTruthy()
    expect(within(table).getByText('viewer through group Readers')).toBeTruthy()
    expect(within(table).getByText("None. Change it on the group's row.")).toBeTruthy()
    // Cy has no direct role: no select and no Remove for that row.
    expect(within(table).getAllByRole('combobox')).toHaveLength(2)
    expect(within(table).getAllByRole('button', { name: /^Remove/ })).toHaveLength(2)
  })

  it('changing a role sends it and reloads the list', async () => {
    const s = server()
    render(App)
    const select = await screen.findByLabelText('Role for Bob')
    await fireEvent.change(select, { target: { value: 'editor' } })
    await waitFor(() => expect(s.calls.some((c) => c[0] === 'PUT')).toBe(true))
    expect(s.calls.find((c) => c[0] === 'PUT').slice(1)).toEqual(['/api/spaces/eng/members/bob', { role: 'editor' }])
    expect(await screen.findByText('Role changed.')).toBeTruthy()
  })

  it('adds a user by exact username with a role', async () => {
    const s = server()
    render(App)
    await fireEvent.input(await screen.findByLabelText('Username'), { target: { value: 'dana' } })
    await fireEvent.change(screen.getByLabelText('Role'), { target: { value: 'editor' } })
    await fireEvent.click(screen.getByRole('button', { name: 'Add' }))
    await waitFor(() => expect(s.calls.some((c) => c[0] === 'PUT')).toBe(true))
    expect(s.calls.find((c) => c[0] === 'PUT').slice(1)).toEqual(['/api/spaces/eng/members/dana', { role: 'editor' }])
  })

  it('finds people as you type and adds the one you pick', async () => {
    const s = server()
    render(App)
    await fireEvent.input(await screen.findByLabelText('Username'), { target: { value: 'dan' } })
    await fireEvent.click(await screen.findByRole('option', { name: /Dana Whitfield/ }))
    expect(screen.getByLabelText('Username').value).toBe('dana')
    await fireEvent.click(screen.getByRole('button', { name: 'Add' }))
    await waitFor(() => expect(s.calls.some((c) => c[0] === 'PUT')).toBe(true))
    expect(s.calls.find((c) => c[0] === 'PUT').slice(1)).toEqual(['/api/spaces/eng/members/dana', { role: 'viewer' }])
  })

  it('an unknown username shows the server message under the field and keeps what was typed', async () => {
    const s = server()
    s.change = () => json(422, { code: 'invalid', message: 'No active user has that username.' })
    render(App)
    const input = await screen.findByLabelText('Username')
    await fireEvent.input(input, { target: { value: 'nobody' } })
    await fireEvent.click(screen.getByRole('button', { name: 'Add' }))
    expect(await screen.findByText('No active user has that username.')).toBeTruthy()
    expect(screen.getByLabelText('Username').value).toBe('nobody')
  })

  it('remove asks first, says what they keep, then removes', async () => {
    const s = server()
    render(App)
    const table = await screen.findByRole('table', { name: 'Members and roles' })
    await fireEvent.click(within(table).getByRole('button', { name: 'Remove Bob' }))
    expect(screen.getByText('They keep editor through group Platform.')).toBeTruthy()
    expect(s.calls.some((c) => c[0] === 'DELETE')).toBe(false)
    await fireEvent.click(screen.getByRole('button', { name: 'Remove access' }))
    await waitFor(() => expect(s.calls.some((c) => c[0] === 'DELETE')).toBe(true))
    expect(s.calls.find((c) => c[0] === 'DELETE')[1]).toBe('/api/spaces/eng/members/bob')
  })

  it('a member with no group access loses access at once, and Cancel changes nothing', async () => {
    const s = server()
    render(App)
    const table = await screen.findByRole('table', { name: 'Members and roles' })
    await fireEvent.click(within(table).getByRole('button', { name: 'Remove Alice' }))
    expect(screen.getByText('They lose access to Engineering at once.')).toBeTruthy()
    await fireEvent.click(screen.getByRole('button', { name: 'Cancel' }))
    expect(screen.queryByText('They lose access to Engineering at once.')).toBeNull()
    expect(s.calls.some((c) => c[0] === 'DELETE')).toBe(false)
  })

  it('the last-admin refusal is shown as the server wrote it and the list is restored', async () => {
    const s = server()
    s.change = () => json(422, { code: 'invalid', message: 'This space needs at least one admin.' })
    render(App)
    const table = await screen.findByRole('table', { name: 'Members and roles' })
    await fireEvent.click(within(table).getByRole('button', { name: 'Remove Alice' }))
    await fireEvent.click(screen.getByRole('button', { name: 'Remove access' }))
    expect(await screen.findByText('This space needs at least one admin.')).toBeTruthy()
    expect(screen.getByText('Nothing changed.')).toBeTruthy()
    expect(within(await screen.findByRole('table')).getAllByText('Alice').length).toBeGreaterThan(0)
  })

  it('lists group rows with a group tag and lets an admin change a group role', async () => {
    const s = server({
      groups: [{ id: 1, name: 'Platform', description: '', role: 'editor', member_count: 2 }],
      availableGroups: [{ id: 2, name: 'Readers', description: '', member_count: 1 }],
    })
    render(App)
    const table = await screen.findByRole('table', { name: 'Members and roles' })
    expect(within(table).getAllByText('Platform').length).toBeGreaterThan(0)
    expect(within(table).getByText('group')).toBeTruthy()
    expect(within(table).getByText('2 members')).toBeTruthy()

    await fireEvent.change(within(table).getByLabelText('Role for Platform'), { target: { value: 'admin' } })
    await waitFor(() => expect(s.calls.some((c) => c[0] === 'PUT' && c[1] === '/api/spaces/eng/groups/1')).toBe(true))
    expect(s.calls.find((c) => c[1] === '/api/spaces/eng/groups/1')[2]).toEqual({ role: 'admin' })
    expect(await screen.findByText('Role changed.')).toBeTruthy()
  })

  it('adds an available group with a role', async () => {
    const s = server({
      groups: [{ id: 1, name: 'Platform', description: '', role: 'editor', member_count: 2 }],
      availableGroups: [{ id: 2, name: 'Readers', description: '', member_count: 1 }],
    })
    render(App)
    await fireEvent.change(await screen.findByLabelText('Group'), { target: { value: '2' } })
    await fireEvent.change(screen.getByLabelText('Group role'), { target: { value: 'viewer' } })
    await fireEvent.click(screen.getByRole('button', { name: 'Add group' }))
    await waitFor(() => expect(s.calls.some((c) => c[0] === 'PUT' && c[1] === '/api/spaces/eng/groups/2')).toBe(true))
    expect(s.calls.find((c) => c[1] === '/api/spaces/eng/groups/2')[2]).toEqual({ role: 'viewer' })
    expect(await screen.findByText('Readers added.')).toBeTruthy()
  })

  it('removes a group after inline confirm', async () => {
    const s = server({
      groups: [{ id: 1, name: 'Platform', description: '', role: 'editor', member_count: 2 }],
    })
    render(App)
    const table = await screen.findByRole('table', { name: 'Members and roles' })
    await fireEvent.click(within(table).getByRole('button', { name: 'Remove Platform' }))
    expect(await screen.findByText('Members who only have access through Platform lose access to Engineering at once.')).toBeTruthy()
    await fireEvent.click(screen.getByRole('button', { name: 'Remove access' }))
    await waitFor(() => expect(s.calls.some((c) => c[0] === 'DELETE' && c[1] === '/api/spaces/eng/groups/1')).toBe(true))
    expect(await screen.findByText('Access removed.')).toBeTruthy()
  })
})

describe('Space trash', () => {
  beforeEach(() => {
    clearToasts()
    visit('/s/eng/settings/trash')
  })

  it('non-admins who open the trash URL see read-only details and never fetch trash', async () => {
    const s = server({ role: 'editor' })
    render(App)
    expect(await screen.findByText('Only space admins can change these details.')).toBeTruthy()
    expect(s.calls.some((c) => c[1].endsWith('/trash'))).toBe(false)
  })

  it('shows DESIGN empty and error states with retry', async () => {
    let fail = true
    as((url) => {
      if (url === '/api/spaces/eng') return json(200, { space: view('admin') })
      if (url === '/api/spaces/eng/trash') {
        return fail
          ? json(500, { code: 'internal', message: 'boom' })
          : json(200, { pages: [] })
      }
    })
    render(App)
    expect(await screen.findByText("Couldn't load the trash.")).toBeTruthy()
    fail = false
    await fireEvent.click(screen.getByRole('button', { name: 'Try again' }))
    expect(
      await screen.findByText(
        'Pages deleted in this space show up here until an admin restores or purges them.',
      ),
    ).toBeTruthy()
  })

  it('lists deleted roots, restores a page, and requires confirm to purge', async () => {
    const trashRows = [
      {
        id: 11,
        title: 'Old Runbook',
        deleted_by: 'Bob',
        deleted_at: Math.floor(Date.now() / 1000) - 3600,
        child_count: 2,
      },
      {
        id: 12,
        title: 'Scratchpad',
        deleted_by: 'Alice',
        deleted_at: Math.floor(Date.now() / 1000) - 7200,
        child_count: 0,
      },
    ]
    const calls = []
    as((url, init) => {
      calls.push([init.method ?? 'GET', url])
      if (url === '/api/spaces/eng') return json(200, { space: view('admin') })
      if (url === '/api/spaces/eng/trash' && (!init.method || init.method === 'GET')) {
        return json(200, { pages: trashRows })
      }
      if (url === '/api/spaces/eng/trash/11/restore' && init.method === 'POST') {
        return json(200, {
          page: { id: 11, title: 'Old Runbook', slug: 'old-runbook', parent_id: null },
          restored_to_top_level: true,
        })
      }
      if (url === '/api/spaces/eng/trash/12' && init.method === 'DELETE') {
        return json(200, { ok: true, id: 12, title: 'Scratchpad', child_count: 0 })
      }
      if (url === '/api/spaces/eng/tree') return json(200, { pages: [] })
    })

    render(App)
    const table = await screen.findByRole('table', { name: 'Deleted pages' })
    expect(within(table).getByText('Old Runbook', { selector: '.title' })).toBeTruthy()
    expect(within(table).getByText('2 child pages')).toBeTruthy()
    expect(within(table).getByText('Bob')).toBeTruthy()

    // Restore Old Runbook -> calls POST /restore and shows toast.
    await fireEvent.click(within(table).getByRole('button', { name: /Restore Old Runbook/ }))
    await waitFor(() =>
      expect(calls.some((c) => c[0] === 'POST' && c[1] === '/api/spaces/eng/trash/11/restore')).toBe(true),
    )
    expect(await screen.findByText('Restored "Old Runbook" to the top level.')).toBeTruthy()
    expect(within(table).queryByText('Old Runbook', { selector: '.title' })).toBeNull()

    // Purge Scratchpad -> opens ConfirmDialog, Cancel does nothing, Confirm sends DELETE.
    await fireEvent.click(within(table).getByRole('button', { name: /Purge Scratchpad/ }))
    const dialog = await screen.findByRole('dialog', { name: 'Purge page' })
    expect(within(dialog).getByText(/This can't be undone\./)).toBeTruthy()
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Cancel' }))
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(calls.some((c) => c[0] === 'DELETE')).toBe(false)

    await fireEvent.click(within(table).getByRole('button', { name: /Purge Scratchpad/ }))
    const dialog2 = await screen.findByRole('dialog', { name: 'Purge page' })
    await fireEvent.click(within(dialog2).getByRole('button', { name: 'Purge permanently' }))
    await waitFor(() =>
      expect(calls.some((c) => c[0] === 'DELETE' && c[1] === '/api/spaces/eng/trash/12')).toBe(true),
    )
    expect(await screen.findByText('Purged "Scratchpad".')).toBeTruthy()
    expect(
      await screen.findByText(
        'Pages deleted in this space show up here until an admin restores or purges them.',
      ),
    ).toBeTruthy()
  })
})

describe('Space delete', () => {
  beforeEach(() => {
    clearToasts()
    visit('/s/eng/settings')
  })

  it('hides the Delete space section from viewers and editors', async () => {
    for (const role of ['viewer', 'editor']) {
      server({ role })
      const r = render(App)
      await screen.findByRole('heading', { name: 'Space settings' })
      expect(screen.queryByRole('heading', { name: 'Delete space' })).toBeNull()
      expect(screen.queryByRole('button', { name: 'Delete space' })).toBeNull()
      r.unmount()
    }
  })

  it('requires typing the space key, keeps dialog open on error, and navigates Home on success', async () => {
    let shouldFail = true
    const calls = []
    as((url, init) => {
      calls.push([init.method ?? 'GET', url])
      if (url === '/api/spaces/eng' && (!init.method || init.method === 'GET')) {
        return json(200, { space: view('admin') })
      }
      if (url === '/api/spaces/eng' && init.method === 'DELETE') {
        return shouldFail
          ? json(500, { code: 'storage', message: 'boom' })
          : json(200, { ok: true })
      }
      if (url === '/api/spaces') return json(200, { spaces: [] })
      if (url.startsWith('/api/recent')) return json(200, { changes: [], next_cursor: null })
    })

    render(App)
    const trigger = await screen.findByRole('button', { name: 'Delete space' })
    await fireEvent.click(trigger)

    const dialog = await screen.findByRole('dialog', { name: 'Delete space' })
    const confirm = within(dialog).getByRole('button', { name: 'Delete space' })
    const input = within(dialog).getByLabelText('Type eng to confirm')

    expect(confirm.disabled).toBe(true)
    await fireEvent.input(input, { target: { value: 'ENG' } })
    expect(confirm.disabled).toBe(true)
    await fireEvent.input(input, { target: { value: 'eng' } })
    expect(confirm.disabled).toBe(false)

    // Failed delete keeps the dialog open with FormAlert.
    await fireEvent.click(confirm)
    expect(await within(dialog).findByText('Space not deleted.')).toBeTruthy()
    expect(screen.getByRole('dialog', { name: 'Delete space' })).toBeTruthy()

    // Successful delete closes dialog, pushes toast, and goes Home.
    shouldFail = false
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Delete space' }))
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())
    expect(calls.some((c) => c[0] === 'DELETE' && c[1] === '/api/spaces/eng')).toBe(true)
    expect(await screen.findByText('Deleted "Engineering".')).toBeTruthy()
    expect(location.pathname).toBe('/')
  })
})

describe('Space export', () => {
  beforeEach(() => visit('/s/eng/settings'))

  it('shows space admins the Export space section with a download link to the export route', async () => {
    server({ role: 'admin' })
    render(App)
    expect(await screen.findByRole('heading', { name: 'Export space' })).toBeTruthy()
    expect(
      screen.getByText('A zip of every page and ticket as Markdown, with attachments, links and comments. History and permissions are not included; use trib backup for a full copy. It opens as an Obsidian vault.'),
    ).toBeTruthy()
    const link = screen.getByRole('link', { name: 'Download zip' })
    expect(link.getAttribute('href')).toBe('/api/spaces/eng/export.zip')
    // The router skips links with `download`, so the browser saves the file instead of opening a screen.
    expect(link.hasAttribute('download')).toBe(true)
  })

  it('hides the section from viewers and editors', async () => {
    for (const role of ['viewer', 'editor']) {
      server({ role })
      const r = render(App)
      await screen.findByRole('heading', { name: 'Space settings' })
      expect(screen.queryByRole('heading', { name: 'Export space' })).toBeNull()
      expect(screen.queryByRole('link', { name: 'Download zip' })).toBeNull()
      r.unmount()
    }
  })

  it('leaves the click to the browser: the router does not cancel it', async () => {
    server({ role: 'admin' })
    render(App)
    const link = await screen.findByRole('link', { name: 'Download zip' })
    // The router listens on window first; this one runs after it and sees whether it cancelled the click.
    let cancelled = null
    const spy = (e) => (cancelled = e.defaultPrevented)
    window.addEventListener('click', spy)
    await fireEvent.click(link)
    window.removeEventListener('click', spy)
    expect(cancelled).toBe(false)
  })
})
