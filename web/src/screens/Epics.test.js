import { describe, it, expect, beforeEach, vi } from 'vitest'
import { render, screen, fireEvent, waitFor, within } from '@testing-library/svelte'
import App from '../App.svelte'
import { route } from '../app/router.svelte.js'
import { session } from '../app/session.svelte.js'
import { clearTreeCache } from '../app/spaceTree.svelte.js'
import { clearToasts } from '../ui/toast.svelte.js'

const json = (status, body) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })
const me = { id: 2, username: 'bob', display_name: 'Bob', is_site_admin: false }
const todo = { id: 1, name: 'To do', category: 'todo' }
const done = { id: 4, name: 'Done', category: 'done' }
const statuses = [{ ...todo, position: 0 }, { ...done, position: 3 }]

const epic = (n, title, status = todo) => ({ id: 200 + n, key: `ENG-${n}`, number: n, space_key: 'eng', title, type: 'epic', status })
const child = (n, status, points = null) => ({ id: 300 + n, key: `ENG-${n}`, number: n, space_key: 'eng', title: `Child ${n}`, type: 'task', status, points })
const epics = [epic(5, 'Login rework'), epic(9, 'Billing overhaul', done), epic(12, 'Empty epic')]
const kids = {
  'ENG-5': [child(20, done, 5), child(21, done, 7), child(22, todo, 18), child(23, todo, null)],
  'ENG-9': [child(30, done), child(31, done, null), child(32, todo)],
  'ENG-12': [],
}

let posts

function open({ role = 'editor', enabled = true, epicList = epics, children = (key) => json(200, { tickets: kids[key], next_cursor: null }), list = () => json(200, { tickets: epicList, next_cursor: null }) } = {}) {
  session.status = 'in'
  session.user = me
  posts = []
  globalThis.fetch = vi.fn(async (url, init) => {
    if (url === '/api/me') return json(200, { user: me })
    if (url === '/api/spaces/eng') return json(200, { space: { key: 'eng', name: 'Engineering', role } })
    if (url === '/api/spaces/eng/tickets/settings') return json(200, { enabled, prefix: 'ENG' })
    if (url === '/api/spaces/eng/ticket-statuses') return json(200, { statuses })
    if (url === '/api/spaces/eng/sprints') return json(200, { sprints: [] })
    if (url === '/api/spaces/eng/tickets' && init?.method === 'POST') {
      posts.push(JSON.parse(init.body))
      return json(201, { page: { id: 9, kind: 'ticket', space_key: 'eng', title: 'New', slug: 'new', html: '', role: 'editor', attachments: [] }, ticket: { key: 'ENG-54', number: 54, type: 'epic', status: todo, labels: [], subtasks: [], fields: [], assignee: null, reporter: null, priority: 'medium' }, events: [] })
    }
    if (url.startsWith('/api/spaces/eng/tickets?type=epic')) return list()
    const m = url.match(/^\/api\/spaces\/eng\/tickets\?epic=([^&]+)&limit=200/)
    if (m) return children(decodeURIComponent(m[1]))
    if (url === '/api/spaces/eng/tickets/54') return json(200, { page: { id: 9, kind: 'ticket', space_key: 'eng', title: 'New', slug: 'new', html: '', role: 'editor', attachments: [] }, ticket: { key: 'ENG-54', number: 54, type: 'epic', status: todo, labels: [], subtasks: [], fields: [], assignee: null, reporter: null, priority: 'medium' }, events: [] })
    if (url.endsWith('/versions')) return json(200, { versions: [], next_cursor: null })
    if (url.endsWith('/comments')) return json(200, { comments: [] })
    return json(404, { code: 'not_found', message: 'x' })
  })
  history.replaceState(null, '', '/s/eng/tickets/epics')
  route.path = '/s/eng/tickets/epics'
  route.search = ''
  route.hash = ''
  return render(App)
}

describe('Epics screen', () => {
  beforeEach(() => {
    clearTreeCache()
    clearToasts()
    document.body.innerHTML = ''
  })

  it('lists every epic with its status, ticket count and progress by count and by points', async () => {
    open()
    await screen.findByRole('heading', { level: 1, name: 'Epics' })
    const list = await screen.findByRole('list', { name: 'Epics' })
    const rows = within(list).getAllByRole('listitem')
    expect(rows).toHaveLength(3)
    await waitFor(() => expect(rows[0].textContent).toContain('2 of 4 done, 12 of 30 points'))
    expect(rows[0].textContent).toContain('4 tickets')
    expect(within(rows[0]).getByRole('link', { name: 'Login rework' }).getAttribute('href')).toBe('/s/eng/t/5')
    expect(within(rows[0]).getByRole('link', { name: /^ENG-5/ }).getAttribute('href')).toBe('/s/eng/t/5')
    await waitFor(() => expect(rows[1].textContent).toContain('2 of 3 done, no points'))
    expect(rows[1].textContent).toContain('Done')
    await waitFor(() => expect(rows[2].textContent).toContain('No tickets in this epic yet.'))
    const bar = within(rows[0]).getByRole('progressbar', { name: 'Progress of ENG-5' })
    expect(bar.getAttribute('aria-valuenow')).toBe('50')
  })

  it('follows the cursor so an epic with more than one page is counted whole', async () => {
    let n = 0
    open({
      epicList: [epics[0]],
      children: () => (++n === 1 ? json(200, { tickets: [child(20, done)], next_cursor: 't1_200' }) : json(200, { tickets: [child(21, todo)], next_cursor: null })),
    })
    await screen.findByText('1 of 2 done, no points')
    expect(globalThis.fetch.mock.calls.some(([u]) => u.includes('cursor=t1_200'))).toBe(true)
  })

  it('shows "Loading the progress…" per epic, and an error for one epic without hiding the others', async () => {
    open({ children: (key) => (key === 'ENG-5' ? json(500, { code: 'storage', message: 'x' }) : json(200, { tickets: kids[key], next_cursor: null })) })
    await screen.findByText("Couldn't load the progress.")
    await screen.findByText('2 of 3 done, no points')
    expect(screen.getAllByRole('alert')).toHaveLength(1)
  })

  it('an editor gets Create epic, which opens the dialog on the Epic type and posts it', async () => {
    open()
    await fireEvent.click(await screen.findByRole('button', { name: 'Create epic' }))
    await screen.findByRole('dialog', { name: 'Create ticket' })
    expect(screen.getByRole('radio', { name: 'Epic' }).getAttribute('aria-checked')).toBe('true')
    await fireEvent.input(screen.getByLabelText(/^Title/), { target: { value: 'Payments' } })
    await fireEvent.click(screen.getAllByRole('button', { name: 'Create ticket' }).at(-1))
    await waitFor(() => expect(posts).toHaveLength(1))
    expect(posts[0]).toMatchObject({ title: 'Payments', type: 'epic' })
    await waitFor(() => expect(location.pathname).toBe('/s/eng/t/54'))
  })

  it('a viewer sees the epics and no Create epic button', async () => {
    open({ role: 'viewer' })
    await screen.findByRole('list', { name: 'Epics' })
    expect(screen.queryByRole('button', { name: 'Create epic' })).toBeNull()
  })

  it('says there are no epics, with Create epic for an editor and a plain line for a viewer', async () => {
    const a = open({ epicList: [] })
    await screen.findByText('No epics yet.')
    expect(screen.getAllByRole('button', { name: 'Create epic' }).length).toBeGreaterThan(0)
    a.unmount()
    document.body.innerHTML = ''
    open({ epicList: [], role: 'viewer' })
    await screen.findByText('An editor of this space can create the first one.')
    expect(screen.queryByRole('button', { name: 'Create epic' })).toBeNull()
  })

  it('says tickets are off, and offers Try again after a server error', async () => {
    const a = open({ enabled: false, role: 'admin' })
    await screen.findByText('Tickets are off in this space.')
    expect(screen.getByRole('link', { name: 'Open ticket settings' })).toBeTruthy()
    a.unmount()
    document.body.innerHTML = ''
    let n = 0
    open({ list: () => (++n === 1 ? json(500, { code: 'storage', message: 'x' }) : json(200, { tickets: epics, next_cursor: null })) })
    await screen.findByText("Couldn't load the epics.")
    await fireEvent.click(screen.getByRole('button', { name: 'Try again' }))
    await screen.findByRole('list', { name: 'Epics' })
  })
})
