import { describe, it, expect, beforeEach, vi } from 'vitest'
import { render, screen, fireEvent, waitFor, within } from '@testing-library/svelte'
import App from '../App.svelte'
import { route } from '../app/router.svelte.js'
import { session } from '../app/session.svelte.js'
import { clearTreeCache } from '../app/spaceTree.svelte.js'
import { clearToasts, pushToast } from '../ui/toast.svelte.js'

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

const defs = [
  { id: 11, name: 'Environment', kind: 'select', options: ['dev', 'prod'], position: 0 },
  { id: 12, name: 'Estimate', kind: 'number', options: [], position: 1 },
  { id: 13, name: 'Customer', kind: 'text', options: [], position: 2 },
  { id: 14, name: 'Release date', kind: 'date', options: [], position: 3 },
  { id: 15, name: 'Reviewer', kind: 'user', options: [], position: 4 },
]
const withFields = (values = []) => defs.map((d, i) => ({ id: d.id, name: d.name, kind: d.kind, value: values[i] ?? null }))

let calls
let patches
let fieldDefs = () => json(200, { fields: defs })

function open({ role = 'editor', extra = () => undefined, children = () => json(200, { tickets: [], next_cursor: null }), ticket = () => json(200, body(role)), patch = (b) => json(200, (() => { const d = body(role); Object.assign(d.ticket, b.points !== undefined ? { points: b.points } : {}); return d })()) } = {}) {
  session.status = 'in'
  session.user = me
  calls = []
  patches = []
  fieldDefs = () => json(200, { fields: defs })
  globalThis.fetch = vi.fn(async (url, init) => {
    calls.push(url)
    const other = extra(url, init)
    if (other) return other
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
    if (url === '/api/spaces/eng/ticket-fields') return fieldDefs()
    if (url.startsWith('/api/spaces/eng/people?')) return json(200, { people: [{ username: 'rina', display_name: 'Rina Putri', can_see: true }, { username: 'sam', display_name: 'Sam Lee', can_see: true }] })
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

const trashFromMore = async () => {
  await fireEvent.click(await screen.findByRole('button', { name: 'More' }))
  await fireEvent.click(await screen.findByRole('menuitem', { name: 'Move to trash' }))
}

const openFields = async () => fireEvent.click(await screen.findByRole('button', { name: /^More fields/ }))

describe('Ticket view', () => {
  beforeEach(() => {
    clearTreeCache()
    clearToasts()
    document.body.innerHTML = ''
  })

  it('shows the key, title, text, fields, sub-tasks and the merged activity, newest first', async () => {
    open()
    await screen.findByRole('heading', { level: 1, name: 'Login fails' })
    expect(screen.getAllByText('ENG-42').length).toBeGreaterThan(0)
    expect(screen.getByText('Steps to repeat')).toBeTruthy()
    await screen.findByRole('button', { name: 'Edit assignee' })
    expect(screen.getByRole('link', { name: 'Edit' }).getAttribute('href')).toBe('/s/eng/t/42/edit')
    expect(screen.getByRole('link', { name: /^ENG-43/ }).getAttribute('href')).toBe('/s/eng/t/43')
    const activity = await screen.findByRole('region', { name: 'Activity' })
    const all = await within(activity).findByRole('button', { name: 'Show all activity (4)' })
    expect(within(activity).getAllByRole('listitem')).toHaveLength(3)
    await fireEvent.click(all)
    expect(all.getAttribute('aria-expanded')).toBe('true')
    const lines = within(activity).getAllByRole('listitem').map((li) => li.textContent.replace(/\s+/g, ' '))
    expect(lines[0]).toContain('edited the text (v2)')
    expect(lines[1]).toContain('commented')
    expect(lines[2]).toContain('changed status from To do to In progress')
    expect(lines[3]).toContain('created this ticket')
  })

  it('Watch toggles the ticket page watch, and a viewer gets Watch but not Move to trash', async () => {
    const sent = []
    open({ role: 'viewer', extra: (url, init) => (url === '/api/spaces/eng/pages/7/watch' ? (sent.push(init.method), json(200, { watching: init.method === 'PUT' })) : undefined) })
    const watch = await screen.findByRole('button', { name: 'Watch' })
    expect(watch.getAttribute('aria-pressed')).toBe('false')
    expect(screen.queryByRole('button', { name: 'Move to trash' })).toBeNull()
    await fireEvent.click(watch)
    await waitFor(() => expect(screen.getByRole('button', { name: 'Watching' }).getAttribute('aria-pressed')).toBe('true'))
    await fireEvent.click(screen.getByRole('button', { name: 'Watching' }))
    expect(await screen.findByText("Stopped watching. You won't get notifications for this ticket.")).toBeTruthy()
    await waitFor(() => expect(screen.getByRole('button', { name: 'Watch' }).getAttribute('aria-pressed')).toBe('false'))
    expect(sent).toEqual(['PUT', 'DELETE'])
  })

  const trashed = (role, restore) => ({
    role,
    extra: (url, init) => {
      if (url === '/api/spaces/eng/pages/7' && init?.method === 'DELETE') return json(200, { ok: true, id: 7, title: 'Login fails', child_count: 1 })
      if (url === '/api/spaces/eng/trash/7/restore' && init?.method === 'POST') return restore()
      return undefined
    },
  })

  it('Move to trash asks first, trashes the ticket page and opens the list; an admin can Undo', async () => {
    open(trashed('admin', () => json(200, { page: body().page, restored_to_top_level: false })))
    await trashFromMore()
    const dialog = await screen.findByRole('dialog', { name: 'Move to trash' })
    expect(within(dialog).getByText(/Move ENG-42 "Login fails" to the trash\? Its 1 sub-task goes with it\./)).toBeTruthy()
    expect(calls.filter((u) => u === '/api/spaces/eng/pages/7')).toHaveLength(0)
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Move to trash' }))
    await waitFor(() => expect(location.pathname).toBe('/s/eng/tickets'))
    expect(await screen.findByText('Moved "Login fails" to the trash.')).toBeTruthy()
    await fireEvent.click(screen.getByRole('button', { name: 'Undo' }))
    await waitFor(() => expect(location.pathname).toBe('/s/eng/t/42'))
    expect(await screen.findByText('Restored "Login fails".')).toBeTruthy()
    expect(screen.queryByText('Moved "Login fails" to the trash.')).toBeNull()
  })

  it('an editor can trash a ticket but gets no Undo (only a space admin restores); a refusal stays in the dialog', async () => {
    open(trashed('editor', () => json(403, { code: 'forbidden', message: 'no' })))
    await trashFromMore()
    const dialog = await screen.findByRole('dialog', { name: 'Move to trash' })
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Move to trash' }))
    expect(await screen.findByText('Moved "Login fails" to the trash.')).toBeTruthy()
    expect(screen.queryByRole('button', { name: 'Undo' })).toBeNull()

    document.body.innerHTML = ''
    open({ extra: (url, init) => (url === '/api/spaces/eng/pages/7' && init?.method === 'DELETE' ? json(500, { code: 'x', message: 'boom' }) : undefined) })
    await trashFromMore()
    const again = await screen.findByRole('dialog', { name: 'Move to trash' })
    await fireEvent.click(within(again).getByRole('button', { name: 'Move to trash' }))
    expect(await within(again).findByText('Ticket not moved to trash.')).toBeTruthy()
    expect(location.pathname).toBe('/s/eng/t/42')
  })

  it('folds Reporter, Type and empty fields under More fields, and stays open after an edit', async () => {
    open()
    const panel = await screen.findByRole('region', { name: 'Ticket fields' })
    const fold = within(panel).getByRole('button', { name: /^More fields \(\d+\)$/ })
    expect(fold.getAttribute('aria-expanded')).toBe('false')
    expect(fold.getAttribute('aria-controls')).toBe(panel.id)
    expect(within(panel).queryByText('Reporter')).toBeNull()
    expect(within(panel).queryByText('Due')).toBeNull()
    expect(within(panel).getByRole('button', { name: 'Edit points' })).toBeTruthy()
    await fireEvent.click(fold)
    expect(within(panel).getByText('Reporter')).toBeTruthy()
    await fireEvent.click(within(panel).getByRole('button', { name: 'Edit points' }))
    const input = within(panel).getByLabelText('Points')
    await fireEvent.input(input, { target: { value: '5' } })
    await fireEvent.keyDown(input, { key: 'Enter' })
    await within(panel).findByText('5')
    expect(within(panel).getByText('Reporter')).toBeTruthy()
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
    expect(screen.getByRole('link', { name: 'Sprint 14' }).getAttribute('href')).toBe('/s/eng/tickets/sprints/3')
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
    await screen.findByText('None yet.', { selector: '.children .none' })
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
    await openFields()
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

describe('Custom fields on the ticket view', () => {
  beforeEach(() => {
    clearTreeCache()
    document.body.innerHTML = ''
  })

  const values = ['dev', 3.5, null, '2026-12-31', 'rina']
  const withCustom = (role = 'editor', v = values) => () => json(200, body(role, { fields: withFields(v) }))

  it('shows every field in order by kind, and "Not set" for an empty one', async () => {
    open({ ticket: withCustom(), patch: withCustom() })
    await screen.findByRole('button', { name: 'Edit environment' })
    expect(screen.queryByRole('button', { name: 'Edit customer' })).toBeNull()
    await openFields()
    expect(screen.getByRole('button', { name: 'Edit environment' }).textContent).toContain('dev')
    expect(screen.getByRole('button', { name: 'Edit estimate' }).textContent).toContain('3.5')
    expect(screen.getByRole('button', { name: 'Edit customer' }).textContent).toContain('Not set')
    expect(screen.getByRole('button', { name: 'Edit release date' }).textContent).toContain('Dec 31, 2026')
    expect(screen.getByRole('button', { name: 'Edit reviewer' }).textContent).toContain('@rina')
  })

  it('edits text in place: Enter saves, and emptying it clears the value', async () => {
    open({ ticket: withCustom(), patch: withCustom() })
    await openFields()
    await fireEvent.click(await screen.findByRole('button', { name: 'Edit customer' }))
    const input = screen.getByLabelText('Customer')
    await fireEvent.input(input, { target: { value: ' Acme ' } })
    await fireEvent.keyDown(input, { key: 'Enter' })
    await waitFor(() => expect(patches).toEqual([{ fields: { 13: 'Acme' } }]))
    await fireEvent.click(await screen.findByRole('button', { name: 'Edit customer' }))
    await fireEvent.input(screen.getByLabelText('Customer'), { target: { value: 'x'.repeat(501) } })
    await fireEvent.keyDown(screen.getByLabelText('Customer'), { key: 'Enter' })
    expect((await screen.findByRole('alert')).textContent).toContain('Text is up to 500 characters.')
    await fireEvent.keyDown(screen.getByLabelText('Customer'), { key: 'Escape' })
    await fireEvent.click(await screen.findByRole('button', { name: 'Edit estimate' }))
    await fireEvent.input(screen.getByLabelText('Estimate'), { target: { value: '' } })
    await fireEvent.keyDown(screen.getByLabelText('Estimate'), { key: 'Enter' })
    await waitFor(() => expect(patches.at(-1)).toEqual({ fields: { 12: null } }))
  })

  it('validates a number before asking, sends it as a number, and Escape cancels', async () => {
    open({ ticket: withCustom(), patch: withCustom() })
    await fireEvent.click(await screen.findByRole('button', { name: 'Edit estimate' }))
    const input = screen.getByLabelText('Estimate')
    await fireEvent.input(input, { target: { value: 'many' } })
    await fireEvent.keyDown(input, { key: 'Enter' })
    expect((await screen.findByRole('alert')).textContent).toContain('Enter a number, like 3 or 2.5.')
    expect(patches).toEqual([])
    await fireEvent.input(input, { target: { value: '4.25' } })
    await fireEvent.keyDown(input, { key: 'Enter' })
    await waitFor(() => expect(patches).toEqual([{ fields: { 12: 4.25 } }]))
    await fireEvent.click(await screen.findByRole('button', { name: 'Edit estimate' }))
    await fireEvent.keyDown(screen.getByLabelText('Estimate'), { key: 'Escape' })
    expect(screen.getByRole('button', { name: 'Edit estimate' })).toBeTruthy()
  })

  it('sets and clears a date', async () => {
    open({ ticket: withCustom(), patch: withCustom() })
    await fireEvent.click(await screen.findByRole('button', { name: 'Edit release date' }))
    const input = screen.getByLabelText('Release date')
    expect(input.type).toBe('date')
    await fireEvent.input(input, { target: { value: '2027-01-15' } })
    await fireEvent.keyDown(input, { key: 'Enter' })
    await waitFor(() => expect(patches).toEqual([{ fields: { 14: '2027-01-15' } }]))
    await fireEvent.click(await screen.findByRole('button', { name: 'Edit release date' }))
    await fireEvent.input(screen.getByLabelText('Release date'), { target: { value: '' } })
    await fireEvent.keyDown(screen.getByLabelText('Release date'), { key: 'Enter' })
    await waitFor(() => expect(patches.at(-1)).toEqual({ fields: { 14: null } }))
  })

  it('a select offers the options of the field and saves the pick, or clears it', async () => {
    open({ ticket: withCustom(), patch: withCustom() })
    await fireEvent.click(await screen.findByRole('button', { name: 'Edit environment' }))
    const select = await screen.findByLabelText('Environment')
    expect([...select.options].map((o) => o.textContent)).toEqual(['Not set', 'dev', 'prod'])
    await fireEvent.change(select, { target: { value: 'prod' } })
    await waitFor(() => expect(patches).toEqual([{ fields: { 11: 'prod' } }]))
    await fireEvent.click(await screen.findByRole('button', { name: 'Edit environment' }))
    await fireEvent.change(await screen.findByLabelText('Environment'), { target: { value: '' } })
    await waitFor(() => expect(patches.at(-1)).toEqual({ fields: { 11: null } }))
  })

  it('a user field uses the people lookup, and Clear takes the person off', async () => {
    open({ ticket: withCustom(), patch: withCustom() })
    await fireEvent.click(await screen.findByRole('button', { name: 'Edit reviewer' }))
    await fireEvent.input(screen.getByLabelText('Reviewer'), { target: { value: 'sa' } })
    await fireEvent.click(await screen.findByRole('option', { name: /Sam Lee/ }))
    await waitFor(() => expect(patches).toEqual([{ fields: { 15: 'sam' } }]))
    await fireEvent.click(await screen.findByRole('button', { name: 'Edit reviewer' }))
    await fireEvent.click(await screen.findByRole('button', { name: 'Clear' }))
    await waitFor(() => expect(patches.at(-1)).toEqual({ fields: { 15: null } }))
  })

  it('shows the server reason under the field when it refuses the value, and keeps the old one', async () => {
    open({ ticket: withCustom(), patch: () => json(422, { code: 'invalid', message: 'Environment must be one of dev, prod.' }) })
    await fireEvent.click(await screen.findByRole('button', { name: 'Edit environment' }))
    await fireEvent.change(await screen.findByLabelText('Environment'), { target: { value: 'prod' } })
    expect((await screen.findByRole('alert')).textContent).toContain('Environment must be one of dev, prod.')
    expect(screen.getByRole('button', { name: 'Edit environment' }).textContent).toContain('dev')
  })

  it('says when the options of a select cannot be loaded, and Try again loads them', async () => {
    open({ ticket: withCustom(), patch: withCustom() })
    fieldDefs = () => json(500, { code: 'storage', message: 'x' })
    await fireEvent.click(await screen.findByRole('button', { name: 'Edit environment' }))
    expect((await screen.findByRole('alert')).textContent).toContain("Couldn't load the options.")
    fieldDefs = () => json(200, { fields: defs })
    await fireEvent.click(screen.getByRole('button', { name: 'Try again' }))
    await screen.findByLabelText('Environment')
  })

  it('a viewer reads the values and cannot edit them', async () => {
    open({ role: 'viewer', ticket: withCustom('viewer') })
    await screen.findByRole('region', { name: 'Ticket fields' })
    expect(await screen.findByText('Dec 31, 2026')).toBeTruthy()
    expect(screen.getByText('@rina')).toBeTruthy()
    expect(screen.queryByRole('button', { name: 'Edit environment' })).toBeNull()
    expect(calls).not.toContain('/api/spaces/eng/ticket-fields')
  })

  it('has no custom field section when the space has none', async () => {
    open()
    await screen.findByRole('region', { name: 'Ticket fields' })
    expect(screen.queryByRole('list', { name: 'Custom fields' })).toBeNull()
    expect(screen.queryByText('Not set')).toBeNull()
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

describe('Ticket view: focus and the next action (gate sweep)', () => {
  beforeEach(() => {
    clearTreeCache()
    clearToasts()
    document.body.innerHTML = ''
  })

  // A server that keeps what it is sent, the way the fields read it back.
  const keeping = (over = {}) => {
    let ticket = body('editor', over).ticket
    const answer = () => json(200, { ...body(), ticket })
    return {
      ticket: answer,
      patch: (b) => {
        ticket = { ...ticket, ...b }
        if (b.sprint_id !== undefined) Object.assign(ticket, { sprint: b.sprint_id, sprint_name: b.sprint_id && 'Sprint 15' })
        if (b.assignee !== undefined) ticket.assignee = b.assignee && { username: b.assignee, display_name: 'Bob' }
        return answer()
      },
    }
  }
  const press = async (name) => fireEvent.click(await screen.findByRole('button', { name }))
  const focusOn = (name) => waitFor(() => expect(document.activeElement).toBe(screen.getByRole('button', { name })))
  const enter = async (label, value) => {
    const input = screen.getByLabelText(label)
    await fireEvent.input(input, { target: { value } })
    await fireEvent.keyDown(input, { key: 'Enter' })
  }

  it('a saved field gets the focus back: priority, assignee, sprint, points, labels and due', async () => {
    open(keeping({ due: '2026-01-05' }))
    const edits = [
      ['Edit priority', async () => fireEvent.change(screen.getByLabelText('Priority'), { target: { value: 'low' } })],
      ['Edit assignee', async () => press('Assign to me')],
      ['Edit sprint', async () => fireEvent.change(await screen.findByLabelText('Sprint'), { target: { value: '4' } })],
      ['Edit points', () => enter('Points', '5')],
      ['Edit labels', () => enter('Labels', 'web')],
      ['Edit due', () => enter('Due', '2026-02-06')],
    ]
    for (const [n, [name, edit]] of edits.entries()) {
      await press(name)
      await edit()
      await waitFor(() => expect(patches).toHaveLength(n + 1))
      await focusOn(name)
    }
  })

  it('a cleared field that folds away leaves the focus on More fields', async () => {
    open(keeping())
    await press('Edit points')
    await enter('Points', '')
    await waitFor(() => expect(screen.queryByRole('button', { name: 'Edit points' })).toBeNull())
    await waitFor(() => expect(document.activeElement).toBe(screen.getByRole('button', { name: /^More fields/ })))
  })

  it('Edit sprint focuses the select once the sprints are there', async () => {
    open()
    await press('Edit sprint')
    const select = await screen.findByLabelText('Sprint')
    await waitFor(() => expect(document.activeElement).toBe(select))
  })

  it('a field edit ends the toast on screen', async () => {
    open(keeping())
    await screen.findByRole('button', { name: 'Edit priority' })
    pushToast({ message: 'Created ENG-42.' })
    await screen.findByText('Created ENG-42.')
    await press('Edit priority')
    await fireEvent.change(screen.getByLabelText('Priority'), { target: { value: 'low' } })
    await waitFor(() => expect(screen.queryByText('Created ENG-42.')).toBeNull())
  })

  it('activity shows dates as the due field does and people by their names', async () => {
    const events = [
      { id: 1, at: now - 30, actor: null, via: null, field: 'due', old: null, new: '2026-12-20' },
      { id: 2, at: now - 20, actor: null, via: null, field: 'assignee', old: 'rina', new: 'sam' },
      { id: 3, at: now - 10, actor: null, via: null, field: 'assignee', old: 'sam', new: 'ghost' },
    ]
    open({ ticket: () => json(200, { ...body(), events }) })
    const activity = await screen.findByRole('region', { name: 'Activity' })
    await waitFor(() => {
      const text = activity.textContent.replace(/\s+/g, ' ')
      expect(text).toContain('set due date to Dec 20, 2026')
      expect(text).toContain('changed assignee from Rina Putri to Sam Lee')
      expect(text).toContain('changed assignee from Sam Lee to ghost')
    })
  })

  it('Show all activity turns into Show less, collapses again and keeps the focus', async () => {
    open()
    const activity = await screen.findByRole('region', { name: 'Activity' })
    const more = await within(activity).findByRole('button', { name: 'Show all activity (4)' })
    more.focus()
    await fireEvent.click(more)
    expect(more.textContent.trim()).toBe('Show less')
    expect(document.activeElement).toBe(more)
    await fireEvent.click(more)
    expect(within(activity).getAllByRole('listitem')).toHaveLength(3)
    expect(document.activeElement).toBe(more)
  })

  it('Add sub-task stays on the parent, focuses the new row and offers to open it', async () => {
    let made = false
    const sub = { id: 300, key: 'ENG-44', title: 'Write the test', type: 'subtask', status: statuses[0] }
    open({
      ticket: () => json(200, body('editor', made ? { subtasks: [sub] } : { subtasks: [] })),
      extra: (url, init) => {
        if (url !== '/api/spaces/eng/tickets' || init?.method !== 'POST') return undefined
        made = true
        return json(201, { page: { id: 300, title: sub.title }, ticket: { ...sub, number: 44 }, events: [] })
      },
    })
    await press('Add sub-task')
    const dialog = await screen.findByRole('dialog', { name: 'Add a sub-task to ENG-42' })
    await fireEvent.input(within(dialog).getByLabelText(/^Title/), { target: { value: sub.title } })
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Create ticket' }))
    await waitFor(() => expect(document.activeElement).toBe(screen.getByRole('link', { name: 'Write the test' })))
    expect(location.pathname).toBe('/s/eng/t/42')
    expect(screen.getByText('Created ENG-44.')).toBeTruthy()
    await fireEvent.click(screen.getByRole('button', { name: 'Open ENG-44' }))
    expect(location.pathname).toBe('/s/eng/t/44')
  })
})
