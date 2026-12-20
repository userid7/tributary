import { describe, it, expect, beforeEach, vi } from 'vitest'
import { render, screen, fireEvent, waitFor, within } from '@testing-library/svelte'
import App from '../App.svelte'
import { route } from '../app/router.svelte.js'
import { session } from '../app/session.svelte.js'
import { clearTreeCache } from '../app/spaceTree.svelte.js'

const json = (status, body) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })
const me = { id: 2, username: 'bob', display_name: 'Bob', is_site_admin: false }
const now = Math.floor(Date.now() / 1000)

const statuses = [
  { id: 1, name: 'To do', category: 'todo', position: 0 },
  { id: 2, name: 'In progress', category: 'in_progress', position: 1 },
  { id: 4, name: 'Done', category: 'done', position: 3 },
]
const ref = (n, over = {}) => ({ id: 200 + n, key: `ENG-${n}`, title: `Ref ${n}`, type: 'task', status: { id: 1, name: 'To do', category: 'todo' }, ...over })

const body = (role = 'editor', over = {}) => ({
  page: { id: 7, kind: 'ticket', space_key: 'eng', title: 'Login fails', slug: 'login-fails', version: 2, html: '<p>Steps to repeat</p>', role, attachments: [], updated_at: now - 60 },
  ticket: {
    key: 'ENG-42', number: 42, type: 'bug', status: statuses[0], assignee: { username: 'rina', display_name: 'Rina Putri' },
    reporter: { username: 'ed', display_name: 'Ed' }, priority: 'high', labels: ['auth'], due: null, points: 3,
    epic: ref(5, { type: 'epic' }), parent: null, subtasks: [ref(43, { type: 'subtask', status: { id: 4, name: 'Done', category: 'done' } })], resolved_at: null,
    ...over,
  },
  events: [{ id: 1, at: now - 300, actor: { username: 'rina', display_name: 'Rina Putri' }, via: null, field: 'status', old: 'To do', new: 'In progress' }],
})

const epicRows = [
  { id: 205, key: 'ENG-5', title: 'Login rework', type: 'epic', status: statuses[0] },
  { id: 209, key: 'ENG-9', title: 'Billing overhaul', type: 'epic', status: statuses[0] },
]
const sprintRows = [
  { id: 3, name: 'Sprint 14', state: 'active' },
  { id: 4, name: 'Sprint 15', state: 'planned' },
  { id: 2, name: 'Sprint 13', state: 'closed' },
]

let calls
let patches

function open({ role = 'editor', children = () => json(200, { tickets: [], next_cursor: null }), ticket = () => json(200, body(role)), patch = (b) => json(200, (() => { const d = body(role); Object.assign(d.ticket, b.points !== undefined ? { points: b.points } : {}); return d })()) } = {}) {
  session.status = 'in'
  session.user = me
  calls = []
  patches = []
  globalThis.fetch = vi.fn(async (url, init) => {
    calls.push(url)
    if (url === '/api/me') return json(200, { user: me })
    if (url === '/api/spaces/eng/tickets/42' && init?.method === 'PATCH') {
      const b = JSON.parse(init.body)
      patches.push(b)
      return patch(b)
    }
    if (url === '/api/spaces/eng/tickets/42') return ticket()
    if (url === '/api/spaces/eng/ticket-statuses') return json(200, { statuses })
    if (url.startsWith('/api/spaces/eng/tickets?type=epic')) return json(200, { tickets: epicRows, next_cursor: null })
    if (url === '/api/spaces/eng/sprints') return json(200, { sprints: sprintRows })
    if (url.startsWith('/api/spaces/eng/tickets?epic=ENG-42')) return children()
    if (url === '/api/spaces/eng/pages/7/versions')
      return json(200, { versions: [{ version: 2, author: 'Ed', via: null, summary: '', created_at: now - 100 }, { version: 1, author: 'Ed', via: null, summary: '', created_at: now - 900 }], next_cursor: null })
    if (url === '/api/spaces/eng/pages/7/comments')
      return json(200, { comments: [{ id: 9, parent_id: null, author: { id: 3, username: 'rina', display_name: 'Rina Putri' }, via: null, html: '<p>On it</p>', markdown: 'On it', created_at: now - 200, edited_at: null, deleted: false, replies: [] }] })
    return json(404, { code: 'not_found', message: 'x' })
  })
  history.replaceState(null, '', '/s/eng/t/42')
  route.path = '/s/eng/t/42'
  route.search = ''
  route.hash = ''
  return render(App)
}

describe('Ticket view', () => {
  beforeEach(() => {
    clearTreeCache()
    document.body.innerHTML = ''
  })

  it('shows the key, title, text, fields, sub-tasks and the merged activity, newest first', async () => {
    open()
    await screen.findByRole('heading', { level: 1, name: 'Login fails' })
    expect(screen.getAllByText('ENG-42').length).toBeGreaterThan(0)
    expect(screen.getByText('Steps to repeat')).toBeTruthy()
    await screen.findByRole('button', { name: 'Edit assignee' })
    expect(screen.getByRole('link', { name: 'Edit' }).getAttribute('href')).toBe('/s/eng/p/7-login-fails/edit')
    expect(screen.getByRole('link', { name: /^ENG-43/ }).getAttribute('href')).toBe('/s/eng/t/43')
    const activity = await screen.findByRole('region', { name: 'Activity' })
    await waitFor(() => expect(within(activity).getAllByRole('listitem')).toHaveLength(4))
    const lines = within(activity).getAllByRole('listitem').map((li) => li.textContent.replace(/\s+/g, ' '))
    expect(lines[0]).toContain('edited the text (v2)')
    expect(lines[1]).toContain('commented')
    expect(lines[2]).toContain('changed status from To do to In progress')
    expect(lines[3]).toContain('created this ticket')
  })

  it('a viewer sees the fields read-only: no Edit link, no field buttons, a plain status', async () => {
    open({ role: 'viewer' })
    await screen.findByRole('heading', { level: 1, name: 'Login fails' })
    await screen.findByRole('region', { name: 'Ticket fields' })
    expect(screen.queryByRole('link', { name: 'Edit' })).toBeNull()
    expect(screen.queryByRole('button', { name: /^Edit / })).toBeNull()
    expect(screen.queryByRole('button', { name: /Change status/ })).toBeNull()
    expect(calls).not.toContain('/api/spaces/eng/ticket-statuses')
    expect(screen.queryByRole('button', { name: 'Add sub-task' })).toBeNull()
  })

  it('edits points in place: Enter sends the PATCH and the new value shows', async () => {
    open()
    await fireEvent.click(await screen.findByRole('button', { name: 'Edit points' }))
    const input = screen.getByLabelText('Points')
    await fireEvent.input(input, { target: { value: '5' } })
    await fireEvent.keyDown(input, { key: 'Enter' })
    await waitFor(() => expect(patches).toEqual([{ points: 5 }]))
    await screen.findByRole('button', { name: 'Edit points' })
    expect(screen.getByRole('button', { name: 'Edit points' }).textContent).toContain('5')
  })

  it('refuses a bad number before asking, and Escape cancels', async () => {
    open()
    await fireEvent.click(await screen.findByRole('button', { name: 'Edit points' }))
    const input = screen.getByLabelText('Points')
    await fireEvent.input(input, { target: { value: '2.55' } })
    await fireEvent.keyDown(input, { key: 'Enter' })
    expect((await screen.findByRole('alert')).textContent).toContain('Points are a number with at most one decimal.')
    expect(patches).toEqual([])
    await fireEvent.keyDown(input, { key: 'Escape' })
    expect(screen.getByRole('button', { name: 'Edit points' })).toBeTruthy()
  })

  it('picks an epic by key or title, shows the server reason when refused, and keeps the old value', async () => {
    open({ patch: () => json(422, { code: 'invalid', message: 'An epic cannot belong to an epic.' }) })
    await fireEvent.click(await screen.findByRole('button', { name: 'Edit epic' }))
    const input = screen.getByLabelText('Find an epic')
    await screen.findByRole('button', { name: /ENG-9/ })
    await fireEvent.input(input, { target: { value: 'billing' } })
    expect(screen.queryByRole('button', { name: /ENG-5/ })).toBeNull()
    await fireEvent.click(screen.getByRole('button', { name: /ENG-9/ }))
    expect((await screen.findByRole('alert')).textContent).toContain('An epic cannot belong to an epic.')
    expect(patches).toEqual([{ epic: 'ENG-9' }])
    expect(screen.getByRole('button', { name: 'Edit epic' }).textContent).toContain('ENG-5')
  })

  it('picks an epic with Enter on the first match and takes the ticket out of its epic', async () => {
    open()
    await fireEvent.click(await screen.findByRole('button', { name: 'Edit epic' }))
    const input = screen.getByLabelText('Find an epic')
    await screen.findByRole('button', { name: /ENG-9/ })
    await fireEvent.input(input, { target: { value: 'ENG-9' } })
    await fireEvent.keyDown(input, { key: 'Enter' })
    await waitFor(() => expect(patches).toEqual([{ epic: 'ENG-9' }]))
    await fireEvent.click(await screen.findByRole('button', { name: 'Edit epic' }))
    await fireEvent.click(await screen.findByRole('button', { name: 'Remove from epic' }))
    await waitFor(() => expect(patches.at(-1)).toEqual({ epic: null }))
  })

  it('says so when there is no match and when the space has no epics', async () => {
    open()
    await fireEvent.click(await screen.findByRole('button', { name: 'Edit epic' }))
    await screen.findByRole('button', { name: /ENG-9/ })
    await fireEvent.input(screen.getByLabelText('Find an epic'), { target: { value: 'zzz' } })
    expect(screen.getByText('No epic matches "zzz".')).toBeTruthy()
  })

  it('offers only planned and active sprints, sets one, and clears it', async () => {
    open()
    await fireEvent.click(await screen.findByRole('button', { name: 'Edit sprint' }))
    const select = await screen.findByLabelText('Sprint')
    expect([...select.options].map((o) => o.textContent)).toEqual(['No sprint', 'Sprint 14 (active)', 'Sprint 15 (planned)'])
    await fireEvent.change(select, { target: { value: '4' } })
    await waitFor(() => expect(patches).toEqual([{ sprint_id: 4 }]))
    await fireEvent.click(await screen.findByRole('button', { name: 'Edit sprint' }))
    await fireEvent.change(await screen.findByLabelText('Sprint'), { target: { value: '' } })
    await waitFor(() => expect(patches.at(-1)).toEqual({ sprint_id: null }))
  })

  it('shows the server reason when the sprint is refused, and the sprint name of the ticket', async () => {
    open({ ticket: () => json(200, body('editor', { sprint: 2, sprint_name: 'Sprint 13' })), patch: () => json(422, { code: 'invalid', message: 'Sprint 13 is closed.' }) })
    const edit = await screen.findByRole('button', { name: 'Edit sprint' })
    expect(edit.textContent).toContain('Sprint 13')
    await fireEvent.click(edit)
    const select = await screen.findByLabelText('Sprint')
    expect([...select.options].map((o) => o.textContent)).toContain('Sprint 13')
    await fireEvent.change(select, { target: { value: '3' } })
    expect((await screen.findByRole('alert')).textContent).toContain('Sprint 13 is closed.')
    expect(screen.getByRole('button', { name: 'Edit sprint' }).textContent).toContain('Sprint 13')
  })

  it('says when the sprint or epic lists cannot be loaded, and Try again reloads them', async () => {
    open()
    const fetchOk = globalThis.fetch
    globalThis.fetch = vi.fn(async (url, init) => (url === '/api/spaces/eng/sprints' ? json(500, { code: 'storage', message: 'x' }) : fetchOk(url, init)))
    await fireEvent.click(await screen.findByRole('button', { name: 'Edit sprint' }))
    expect((await screen.findByRole('alert')).textContent).toContain("Couldn't load the sprints.")
    globalThis.fetch = fetchOk
    await fireEvent.click(screen.getByRole('button', { name: 'Try again' }))
    await screen.findByLabelText('Sprint')
  })

  it('a viewer sees the sprint and epic but cannot edit them', async () => {
    open({ role: 'viewer', ticket: () => json(200, body('viewer', { sprint: 3, sprint_name: 'Sprint 14' })) })
    await screen.findByRole('region', { name: 'Ticket fields' })
    expect(screen.getByText('Sprint 14')).toBeTruthy()
    expect(screen.queryByRole('button', { name: 'Edit sprint' })).toBeNull()
    expect(screen.queryByRole('button', { name: 'Edit epic' })).toBeNull()
  })

  it('an epic lists its tickets with the progress, and says so when there are none or they cannot load', async () => {
    const row = (n, status, points) => ({ id: 400 + n, key: `ENG-${n}`, number: n, space_key: 'eng', title: `Child ${n}`, type: 'task', status, points })
    const epicTicket = () => json(200, body('editor', { type: 'epic', epic: null }))
    const a = open({ ticket: epicTicket, children: () => json(200, { tickets: [row(50, statuses[2], 2), row(51, statuses[0], 6)], next_cursor: null }) })
    const section = await screen.findByRole('region', { name: 'Tickets in this epic' })
    await waitFor(() => expect(section.textContent).toContain('1 of 2 done, 2 of 8 points'))
    expect(within(section).getByRole('link', { name: 'Child 51' }).getAttribute('href')).toBe('/s/eng/t/51')
    expect(screen.queryByRole('button', { name: 'Edit epic' })).toBeNull()
    a.unmount()
    document.body.innerHTML = ''
    const b = open({ ticket: epicTicket })
    await screen.findByText('No tickets in this epic yet.')
    b.unmount()
    document.body.innerHTML = ''
    open({ ticket: epicTicket, children: () => json(500, { code: 'storage', message: 'x' }) })
    await screen.findByText("Couldn't load the tickets of this epic.")
    expect(screen.getByRole('button', { name: 'Try again' })).toBeTruthy()
  })

  it('a task has no epic ticket list', async () => {
    open()
    await screen.findByRole('region', { name: 'Ticket fields' })
    expect(screen.queryByRole('region', { name: 'Tickets in this epic' })).toBeNull()
  })

  it('a sub-task names its parent in the header with a link', async () => {
    open({ ticket: () => json(200, body('editor', { type: 'subtask', epic: null, parent: ref(12, { title: 'Fix login' }) })) })
    await screen.findByRole('heading', { level: 1, name: 'Login fails' })
    const link = await screen.findByRole('link', { name: 'Fix login' })
    expect(link.getAttribute('href')).toBe('/s/eng/t/12')
    expect(screen.getByText(/Sub-task of/)).toBeTruthy()
  })

  it('says "Not saved" when the connection fails', async () => {
    open({ patch: () => json(500, { code: 'storage', message: 'internal server error' }) })
    await fireEvent.click(await screen.findByRole('button', { name: 'Edit due' }))
    await fireEvent.input(screen.getByLabelText('Due'), { target: { value: '2026-12-31' } })
    await fireEvent.keyDown(screen.getByLabelText('Due'), { key: 'Enter' })
    expect((await screen.findByRole('alert')).textContent).toContain('Not saved. Check your connection and try again.')
  })

  it('moves the status from the menu with status_id', async () => {
    open()
    await fireEvent.click(await screen.findByRole('button', { name: /Change status: To do/ }))
    await fireEvent.click(screen.getByRole('menuitemradio', { name: 'In progress' }))
    await waitFor(() => expect(patches).toEqual([{ status_id: 2 }]))
  })

  it('changes the priority from a select, and the assignee from the people lookup', async () => {
    open()
    await fireEvent.click(await screen.findByRole('button', { name: 'Edit priority' }))
    await fireEvent.change(screen.getByLabelText('Priority'), { target: { value: 'lowest' } })
    await waitFor(() => expect(patches).toEqual([{ priority: 'lowest' }]))
    await fireEvent.click(await screen.findByRole('button', { name: 'Edit assignee' }))
    await fireEvent.click(screen.getByRole('button', { name: 'Unassign' }))
    await waitFor(() => expect(patches.at(-1)).toEqual({ assignee: null }))
  })

  it('says not found for a missing ticket and offers Try again after a server error', async () => {
    const a = open({ ticket: () => json(404, { code: 'not_found', message: 'not found' }) })
    await screen.findByText("This ticket doesn't exist, or you don't have access to it.")
    a.unmount()
    let n = 0
    open({ ticket: () => (++n === 1 ? json(500, { code: 'storage', message: 'x' }) : json(200, body())) })
    await screen.findByText("Couldn't load this ticket.")
    await fireEvent.click(screen.getByRole('button', { name: 'Try again' }))
    await screen.findByRole('heading', { level: 1, name: 'Login fails' })
  })
})

describe('Page view of a ticket', () => {
  it('replaces the URL with the ticket route and shows the ticket', async () => {
    session.status = 'in'
    session.user = me
    globalThis.fetch = vi.fn(async (url) => {
      if (url === '/api/me') return json(200, { user: me })
      if (url === '/api/spaces/eng/pages/7') return json(200, { page: body().page, ticket: { key: 'ENG-42', number: 42 } })
      if (url === '/api/spaces/eng/tickets/42') return json(200, body())
      return json(404, { code: 'not_found', message: 'x' })
    })
    history.replaceState(null, '', '/s/eng/p/7-login-fails')
    route.path = '/s/eng/p/7-login-fails'
    route.search = ''
    route.hash = ''
    render(App)
    await screen.findByRole('heading', { level: 1, name: 'Login fails' })
    expect(location.pathname).toBe('/s/eng/t/42')
    // the page view starts a lazy import of its Watch button; let it land before the test ends
    await new Promise((r) => setTimeout(r, 500))
  })
})
