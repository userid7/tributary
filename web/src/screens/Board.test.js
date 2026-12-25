import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest'
import { render, screen, fireEvent, waitFor, within } from '@testing-library/svelte'
import App from '../App.svelte'
import { route } from '../app/router.svelte.js'
import { session } from '../app/session.svelte.js'
import { toasts } from '../ui/toast.svelte.js'
import { narrow } from '../app/viewport.svelte.js'
import { layout, unlayout, at, down, move, up } from '../app/dnd.test.helper.js'

const json = (status, body) => new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })
const me = { id: 2, username: 'bob', display_name: 'Bob', is_site_admin: false }
const statuses = [
  { id: 1, name: 'To do', category: 'todo', position: 0 },
  { id: 2, name: 'In progress', category: 'in_progress', position: 1 },
  { id: 4, name: 'Done', category: 'done', position: 3 },
]
const ticket = (n, statusIdx = 0, over = {}) => ({
  id: 100 + n, key: `ENG-${n}`, number: n, space_key: 'eng', title: `Ticket ${n}`, type: 'task',
  status: { id: statuses[statusIdx].id, name: statuses[statusIdx].name, category: statuses[statusIdx].category },
  assignee: null, priority: 'medium', labels: [], due: null, points: null, sprint: 7, updated_at: 1, ...over,
})
const totals = { tickets: 4, done_tickets: 1, points: 12, done_points: 3 }
const sprint = (over = {}) => ({ id: 7, name: 'Sprint 14', goal: 'Ship the board', starts_on: '2026-12-14', ends_on: '2099-12-25', state: 'active', closed_at: null, totals, ...over })
const planned = { id: 8, name: 'Sprint 15', goal: '', starts_on: null, ends_on: null, state: 'planned', closed_at: null, totals: { tickets: 0, done_tickets: 0, points: 0, done_points: 0 } }
const four = () => [ticket(1, 0), ticket(2, 0), ticket(3, 1, { points: 5, assignee: { username: 'rina', display_name: 'Rina Putri' }, labels: ['web'] }), ticket(4, 2)]

let calls

function open({ role = 'editor', enabled = true, sprints = [sprint(), planned], tickets = four(), list, post, search = '' } = {}) {
  session.status = 'in'
  session.user = me
  calls = []
  globalThis.fetch = vi.fn(async (url, init) => {
    calls.push({ url, method: init?.method ?? 'GET', body: init?.body ? JSON.parse(init.body) : undefined })
    if (url === '/api/me') return json(200, { user: me })
    if (url === '/api/spaces/eng') return json(200, { space: { key: 'eng', name: 'Engineering', role } })
    if (url === '/api/spaces/eng/tickets/settings') return json(200, { enabled, prefix: 'ENG' })
    if (url === '/api/spaces/eng/ticket-statuses') return json(200, { statuses })
    if (url === '/api/spaces/eng/sprints' && (init?.method ?? 'GET') === 'GET') return json(200, { sprints })
    if (url.startsWith('/api/spaces/eng/tickets?type=epic&sort=key')) return json(200, { tickets: [ticket(5, 0, { type: 'epic', title: 'Login rework' })], next_cursor: null })
    if (url.startsWith('/api/spaces/eng/tickets?')) return list ? list(url) : json(200, { tickets, next_cursor: null })
    if (post && init?.method === 'POST') {
      const r = post(url, JSON.parse(init.body))
      if (r) return r
    }
    return json(404, { code: 'not_found', message: 'x' })
  })
  history.replaceState(null, '', `/s/eng/tickets/board${search}`)
  route.path = '/s/eng/tickets/board'
  route.search = search
  return render(App)
}

const boardCalls = () => calls.filter((c) => c.url.startsWith('/api/spaces/eng/tickets?') && !c.url.startsWith('/api/spaces/eng/tickets?type=epic&sort=key'))
const card = (key) => document.querySelector(`[data-item="${key}"]`)
const column = (name) => screen.getByRole('region', { name })
const keysIn = (name) => within(column(name)).queryAllByRole('link').map((a) => a.textContent)
const posts = () => calls.filter((c) => c.method === 'POST')
const drag = async (key, to) => {
  const from = { x: 10, y: 110 }
  await down(card(key), from)
  await move({ x: from.x + 20, y: from.y })
  await move(to)
  await up(to)
  await new Promise((r) => setTimeout(r, 5)) // the click a drop swallows is cleared by a timer, as in a browser
}

describe('Board', () => {
  beforeEach(() => {
    document.body.innerHTML = ''
    layout()
  })
  afterEach(unlayout)

  it('shows a column per status with counts, points and cards, for the active sprint', async () => {
    open()
    expect(await screen.findByRole('heading', { name: 'Sprint 14' })).toBeTruthy()
    await screen.findByRole('region', { name: 'To do' })
    expect(boardCalls()[0].url).toBe('/api/spaces/eng/tickets?sprint=active&limit=200')
    expect(keysIn('To do')).toEqual(['Ticket 1', 'Ticket 2'])
    expect(keysIn('In progress')).toEqual(['Ticket 3'])
    expect(within(column('In progress')).getByText('5 pts')).toBeTruthy()
    expect(screen.getByText('Ship the board')).toBeTruthy()
    expect(screen.getByText('1 ticket · 3 of 12 points done'.replace('1 ticket', '4 tickets'))).toBeTruthy()
    expect(screen.getByRole('link', { name: 'Sprint report' }).getAttribute('href')).toBe('/s/eng/tickets/sprints/7')
    expect(screen.getByRole('link', { name: 'Board' }).getAttribute('aria-current')).toBe('page')
    expect(screen.getByRole('link', { name: 'Ticket 3' }).getAttribute('href')).toBe('/s/eng/t/3')
  })

  it('under 800 px More holds Complete sprint and Sprint report, and the goal stays on the report', async () => {
    narrow.on = true
    try {
      open()
      await screen.findByRole('region', { name: 'To do' })
      expect(screen.queryByRole('button', { name: 'Complete sprint' })).toBeNull()
      expect(screen.queryByText('Ship the board')).toBeNull()
      await fireEvent.click(screen.getByRole('button', { name: 'More' }))
      expect(screen.getAllByRole('menuitem').map((i) => i.textContent.trim())).toEqual(['Complete sprint', 'Sprint report'])
    } finally {
      narrow.on = false
    }
  })

  it('with no sprint running it lists all open tickets and says where to start one', async () => {
    open({ sprints: [planned] })
    expect(await screen.findByRole('heading', { name: 'All open tickets' })).toBeTruthy()
    expect(boardCalls()[0].url).toBe('/api/spaces/eng/tickets?category=open&limit=200')
    expect(screen.getAllByRole('link', { name: 'Backlog' }).map((a) => a.getAttribute('href'))).toEqual(['/s/eng/tickets/backlog', '/s/eng/tickets/backlog'])
    expect(screen.queryByRole('button', { name: 'Complete sprint' })).toBeNull()
  })

  it('dropping a card on another column posts the move with its neighbours and shows it at once', async () => {
    let finish
    open({ post: () => new Promise((r) => (finish = () => r(json(200, { ticket: {} })))) })
    await screen.findByRole('region', { name: 'In progress' })
    await drag('ENG-1', at(1, 0)) // above Ticket 3
    expect(posts().at(-1)).toMatchObject({ url: '/api/spaces/eng/tickets/1/move', body: { status_id: 2, before: 'ENG-3' } })
    expect(keysIn('In progress')).toEqual(['Ticket 1', 'Ticket 3']) // before the server answers
    expect(keysIn('To do')).toEqual(['Ticket 2'])
    finish()
    await waitFor(() => expect(screen.getByText('ENG-1 moved to In progress, position 1 of 2.')).toBeTruthy())
    expect(keysIn('In progress')).toEqual(['Ticket 1', 'Ticket 3'])
  })

  it('a drop below the last card sends only `after`, and a drop in the same place sends nothing', async () => {
    open({ post: () => json(200, { ticket: {} }) })
    await screen.findByRole('region', { name: 'In progress' })
    await drag('ENG-1', { x: 310, y: 400 })
    expect(posts().at(-1).body).toEqual({ status_id: 2, after: 'ENG-3' })
    const before = posts().length
    await drag('ENG-2', { x: 10, y: 110 }) // back above itself
    expect(posts().length).toBe(before)
  })

  it('rolls the card back and says why when the server refuses the move', async () => {
    open({ post: () => json(422, { code: 'invalid', message: 'Give the neighbours in order.' }) })
    await screen.findByRole('region', { name: 'In progress' })
    await drag('ENG-1', at(1, 0))
    const alert = await screen.findByRole('alert')
    expect(alert.textContent).toContain('Not moved. Give the neighbours in order.')
    expect(keysIn('To do')).toEqual(['Ticket 1', 'Ticket 2'])
    expect(keysIn('In progress')).toEqual(['Ticket 3'])
    await fireEvent.click(within(alert).getByRole('button', { name: 'Dismiss' }))
    await waitFor(() => expect(screen.queryByRole('alert')).toBeNull())
  })

  it('a network failure rolls back with the connection message', async () => {
    open({ post: () => new Response('', { status: 500 }) })
    await screen.findByRole('region', { name: 'In progress' })
    await drag('ENG-2', at(1, 1))
    expect((await screen.findByRole('alert')).textContent).toContain('Not moved. Check your connection and try again.')
    expect(keysIn('To do')).toEqual(['Ticket 1', 'Ticket 2'])
  })

  it('the Move menu moves a card to another status (the bottom), up and down', async () => {
    open({ post: () => json(200, { ticket: {} }) })
    await screen.findByRole('region', { name: 'In progress' })
    const menu = (key) => within(screen.getByRole('group', { name: `Move ${key}` }))
    await fireEvent.click(menu('ENG-1').getByRole('button', { name: 'Move' }))
    await fireEvent.click(screen.getByRole('menuitem', { name: 'Move to In progress' }))
    expect(posts().at(-1)).toMatchObject({ url: '/api/spaces/eng/tickets/1/move', body: { status_id: 2, after: 'ENG-3' } })
    await waitFor(() => expect(keysIn('In progress')).toEqual(['Ticket 3', 'Ticket 1']))

    await fireEvent.click(menu('ENG-1').getByRole('button', { name: 'Move' }))
    await fireEvent.click(screen.getByRole('menuitem', { name: 'Move up' }))
    await waitFor(() => expect(posts().at(-1).body).toEqual({ status_id: 2, before: 'ENG-3' }))
    await waitFor(() => expect(keysIn('In progress')).toEqual(['Ticket 1', 'Ticket 3']))

    await fireEvent.click(menu('ENG-3').getByRole('button', { name: 'Move' }))
    expect(screen.getByRole('menuitem', { name: 'Move down' }).disabled).toBe(true) // the last card of its column
    expect(screen.getByRole('menuitem', { name: 'Move up' }).disabled).toBe(false)
  })

  it('viewers see the board read-only: no Move menus, no drag, no buttons', async () => {
    open({ role: 'viewer', post: () => json(200, {}) })
    await screen.findByRole('region', { name: 'In progress' })
    expect(screen.queryByRole('button', { name: 'Move' })).toBeNull()
    expect(screen.queryByRole('button', { name: 'Complete sprint' })).toBeNull()
    expect(screen.queryByRole('button', { name: 'Create ticket' })).toBeNull()
    await drag('ENG-1', at(1, 0))
    expect(posts().length).toBe(0)
    expect(keysIn('To do')).toEqual(['Ticket 1', 'Ticket 2'])
  })

  it('filters live in the address and the request; Clear filters removes them', async () => {
    open({ search: '?assignee=me&type=bug&label=web' })
    await screen.findByRole('region', { name: 'In progress' })
    expect(boardCalls()[0].url).toBe('/api/spaces/eng/tickets?sprint=active&assignee=me&type=bug&label=web&limit=200')
    await fireEvent.change(screen.getByLabelText('Type'), { target: { value: 'story' } })
    await waitFor(() => expect(location.search).toBe('?assignee=me&type=story&label=web'))
    await fireEvent.click(screen.getByRole('button', { name: 'Clear filters' }))
    await waitFor(() => expect(location.search).toBe(''))
  })

  it('filters by epic: the address and the request carry it, and Clear filters removes it', async () => {
    open()
    await screen.findByRole('region', { name: 'In progress' })
    await screen.findByRole('option', { name: 'ENG-5 Login rework' })
    expect(within(screen.getByLabelText('Epic')).getAllByRole('option').map((o) => o.textContent)).toEqual(['Any epic', 'No epic', 'ENG-5 Login rework'])
    await fireEvent.change(screen.getByLabelText('Epic'), { target: { value: 'ENG-5' } })
    await waitFor(() => expect(location.search).toBe('?epic=ENG-5'))
    await waitFor(() => expect(boardCalls().at(-1).url).toBe('/api/spaces/eng/tickets?sprint=active&epic=ENG-5&limit=200'))
    await fireEvent.change(screen.getByLabelText('Epic'), { target: { value: 'none' } })
    await waitFor(() => expect(boardCalls().at(-1).url).toBe('/api/spaces/eng/tickets?sprint=active&epic=none&limit=200'))
    await fireEvent.click(screen.getByRole('button', { name: 'Clear filters' }))
    await waitFor(() => expect(location.search).toBe(''))
    await waitFor(() => expect(screen.getByLabelText('Epic').value).toBe(''))
  })

  it('says so when nothing is on the board, with the right next step', async () => {
    open({ tickets: [], search: '?type=bug' })
    expect(await screen.findByText('No tickets match these filters.')).toBeTruthy()
    document.body.innerHTML = ''
    open({ tickets: [] })
    expect(await screen.findByText(/No tickets are in this sprint yet/)).toBeTruthy()
    expect(screen.getByRole('link', { name: 'Open the Backlog' }).getAttribute('href')).toBe('/s/eng/tickets/backlog')
    document.body.innerHTML = ''
    open({ tickets: [], sprints: [] })
    expect(await screen.findByRole('button', { name: 'Create ticket' })).toBeTruthy()
    expect(await screen.findByText(/Create the first ticket/)).toBeTruthy()
  })

  it('shows an error with Try again, and the server reason for a refused filter', async () => {
    let n = 0
    open({ list: () => (n++ === 0 ? json(500, { code: 'x', message: 'boom' }) : json(200, { tickets: four(), next_cursor: null })) })
    expect(await screen.findByText("Couldn't load the board.")).toBeTruthy()
    await fireEvent.click(screen.getByRole('button', { name: 'Try again' }))
    expect(await screen.findByRole('region', { name: 'In progress' })).toBeTruthy()
    document.body.innerHTML = ''
    open({ list: () => json(422, { code: 'invalid', message: 'Unknown type.' }), search: '?type=zzz' })
    expect(await screen.findByText('These filters did not work: Unknown type.')).toBeTruthy()
  })

  it('says when tickets are off in the space', async () => {
    open({ enabled: false })
    expect(await screen.findByText('Tickets are off in this space.')).toBeTruthy()
  })

  it('Complete sprint: counts, a choice of where unfinished tickets go, the close call and a server refusal', async () => {
    let answer = json(422, { code: 'invalid', message: 'Only the active sprint can close.' })
    open({ post: (url) => (url.endsWith('/close') ? answer : undefined) })
    await fireEvent.click(await screen.findByRole('button', { name: 'Complete sprint' }))
    const dialog = await screen.findByRole('dialog', { name: 'Complete Sprint 14?' })
    expect(within(dialog).getByText('1 done, 3 not done')).toBeTruthy()
    await fireEvent.click(within(dialog).getByRole('radio', { name: 'Sprint 15' }))
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Complete Sprint 14' }))
    await waitFor(() => expect(posts().at(-1)).toMatchObject({ url: '/api/spaces/eng/sprints/7/close', body: { move_to: '8' } }))
    expect(await within(dialog).findByText('Only the active sprint can close.')).toBeTruthy()

    answer = json(200, { sprint: sprint({ state: 'closed' }) })
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Complete Sprint 14' }))
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())
    expect(calls.filter((c) => c.url === '/api/spaces/eng/sprints' && c.method === 'GET').length).toBeGreaterThan(1) // sprints reloaded
  })

  it('a Move menu choice leaves focus on the moved card menu, in its new column', async () => {
    open({ post: (url) => (url.endsWith('/move') ? json(200, {}) : null) })
    await screen.findByRole('region', { name: 'To do' })
    const menu = () => card('ENG-1').querySelector('.move [aria-controls]')
    await fireEvent.click(menu())
    await fireEvent.click(screen.getByRole('menuitem', { name: 'Move to In progress' }))
    await waitFor(() => expect(keysIn('In progress')).toContain('Ticket 1'))
    await waitFor(() => expect(document.activeElement).toBe(menu()))
  })

  it('Complete sprint says so and leaves focus on the board heading', async () => {
    const sprints = [sprint(), planned]
    open({ sprints, post: (url) => (url.endsWith('/sprints/7/close') ? (sprints.splice(0, 1), json(200, {})) : null) })
    await fireEvent.click(await screen.findByRole('button', { name: 'Complete sprint' }))
    await fireEvent.click(within(await screen.findByRole('dialog')).getByRole('button', { name: 'Complete Sprint 14' }))
    await waitFor(() => expect(toasts[0]?.message).toBe('Completed Sprint 14. 3 open tickets moved to Backlog.'))
    await waitFor(() => expect(document.activeElement).toBe(screen.getByRole('heading', { level: 1, name: 'All open tickets' })))
  })
})
