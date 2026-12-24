import { describe, it, expect, beforeEach, vi } from 'vitest'
import { render, screen, fireEvent, waitFor, within } from '@testing-library/svelte'
import App from '../App.svelte'
import { route } from '../app/router.svelte.js'
import { session } from '../app/session.svelte.js'
import { localDay } from '../app/board.js'

const json = (status, body) => new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })
const me = { id: 2, username: 'bob', display_name: 'Bob', is_site_admin: false }
const todo = { id: 1, name: 'To do', category: 'todo' }
const done = { id: 4, name: 'Done', category: 'done' }
const totals = { tickets: 3, done_tickets: 1, points: 12, done_points: 3 }
const sprint = (over = {}) => ({ id: 7, name: 'Sprint 14', goal: 'Ship it', starts_on: '2026-12-14', ends_on: '2099-12-25', state: 'active', closed_at: null, totals, ...over })
const planned = { id: 8, name: 'Sprint 15', goal: '', starts_on: '2099-12-28', ends_on: '2099-12-31', state: 'planned', closed_at: null, totals: { tickets: 0, done_tickets: 0, points: 0, done_points: 0 } }
const t = (n, status = todo) => ({ id: 100 + n, key: `ENG-${n}`, number: n, space_key: 'eng', title: `Ticket ${n}`, type: 'task', status, assignee: null, priority: 'medium', labels: [], points: null, sprint: 7, updated_at: 1 })
const burn = { unit: 'points', total: 12, days: [{ date: '2026-12-14', remaining: 12 }, { date: '2026-12-15', remaining: 9 }], ideal: [{ date: '2026-12-14', remaining: 12 }, { date: '2026-12-15', remaining: 6 }, { date: '2026-12-16', remaining: 0 }] }

let calls

function open({ id = 7, role = 'editor', sprints = [sprint(), planned], burndown = () => json(200, burn), tickets, post } = {}) {
  session.status = 'in'
  session.user = me
  calls = []
  globalThis.fetch = vi.fn(async (url, init) => {
    const method = init?.method ?? 'GET'
    calls.push({ url, method, body: init?.body ? JSON.parse(init.body) : undefined })
    if (url === '/api/me') return json(200, { user: me })
    if (url === '/api/spaces/eng') return json(200, { space: { key: 'eng', name: 'Engineering', role } })
    if (url === '/api/spaces/eng/tickets/settings') return json(200, { enabled: true, prefix: 'ENG' })
    if (url === '/api/spaces/eng/ticket-statuses') return json(200, { statuses: [todo, done] })
    if (url === '/api/spaces/eng/sprints' && method === 'GET') return json(200, { sprints })
    if (/\/sprints\/\d+\/burndown(\?.*)?$/.test(url)) return burndown(url)
    if (url.startsWith('/api/spaces/eng/tickets?') && tickets) return tickets()
    if (url.startsWith('/api/spaces/eng/tickets?')) return json(200, { tickets: [t(1), t(2, done), t(3)], next_cursor: null })
    if (method === 'POST' && post) return post(url, init.body ? JSON.parse(init.body) : undefined)
    return json(404, { code: 'not_found', message: 'x' })
  })
  history.replaceState(null, '', `/s/eng/tickets/sprints/${id}`)
  route.path = `/s/eng/tickets/sprints/${id}`
  route.search = ''
  return render(App)
}

describe('Sprint report', () => {
  beforeEach(() => {
    document.body.innerHTML = ''
  })

  it('shows the sprint header, the burndown with both lines and a hidden table, and the sprint tickets', async () => {
    const { container } = open()
    expect(await screen.findByRole('heading', { name: 'Sprint 14' })).toBeTruthy()
    expect(screen.getByText('3 tickets · 3 of 12 points done')).toBeTruthy()
    await screen.findByRole('img', { name: /points done/ })
    expect(container.querySelector('path.actual')).toBeTruthy()
    expect(container.querySelector('path.ideal')).toBeTruthy()
    expect(calls.map((c) => c.url)).toContain(`/api/spaces/eng/sprints/7/burndown?today=${localDay()}`)
    expect(calls.map((c) => c.url)).toContain('/api/spaces/eng/tickets?sprint=7&limit=200')
    const hidden = screen.getByRole('table', { name: 'Burndown data' })
    expect(within(hidden).getAllByRole('row').length).toBe(4)
    const list = await screen.findByRole('table', { name: 'Tickets in this sprint' })
    expect(within(list).getByRole('link', { name: 'Ticket 2' }).getAttribute('href')).toBe('/s/eng/t/2')
    expect(screen.getByRole('link', { name: 'Back to the Backlog' }).getAttribute('href')).toBe('/s/eng/tickets/backlog')
  })

  it('a rejected ticket list names the server cause, not the network', async () => {
    open({ tickets: () => json(422, { code: 'invalid', message: 'The category is todo, in_progress, done or open.' }) })
    expect(await screen.findByText('The category is todo, in_progress, done or open.')).toBeTruthy()
    expect(screen.queryByText(/check that the server is running/)).toBeNull()
  })

  it('a planned sprint says it has not started and asks for no burndown', async () => {
    open({ id: 8 })
    expect(await screen.findByText("Sprint 15 hasn't started. The burndown begins on its first day.")).toBeTruthy()
    expect(calls.some((c) => c.url.includes('/burndown'))).toBe(false)
    expect(screen.queryByRole('button', { name: 'Complete sprint' })).toBeNull()
  })

  it('sends the browser day, and asks again without it when the server finds the clock a day off', async () => {
    open({ burndown: (url) => (url.includes('today=') ? json(400, { code: 'bad_request', message: "today must be within one day of the server's date, 2026-12-24." }) : json(200, burn)) })
    await screen.findByRole('img', { name: /points done/ })
    const urls = calls.map((c) => c.url).filter((u) => u.includes('/burndown'))
    expect(urls).toEqual([`/api/spaces/eng/sprints/7/burndown?today=${localDay()}`, '/api/spaces/eng/sprints/7/burndown'])
  })

  it('a failed burndown offers Try again and the rest of the report still shows', async () => {
    let n = 0
    open({ burndown: () => (n++ === 0 ? json(500, { code: 'x', message: 'boom' }) : json(200, burn)) })
    expect(await screen.findByText("Couldn't load the burndown.")).toBeTruthy()
    expect(await screen.findByRole('table', { name: 'Tickets in this sprint' })).toBeTruthy()
    await fireEvent.click(screen.getByRole('button', { name: 'Try again' }))
    expect(await screen.findByRole('img', { name: /points done/ })).toBeTruthy()
  })

  it('an unknown sprint says so and links back to the Backlog', async () => {
    open({ id: 99 })
    expect(await screen.findByText('No such sprint.')).toBeTruthy()
    expect(screen.getByRole('link', { name: 'Back to the Backlog' })).toBeTruthy()
  })

  it('Complete sprint is for editors of a running sprint and closes it', async () => {
    open({ post: (url) => (url.endsWith('/sprints/7/close') ? json(200, { sprint: sprint({ state: 'closed' }) }) : undefined) })
    await fireEvent.click(await screen.findByRole('button', { name: 'Complete sprint' }))
    const dialog = await screen.findByRole('dialog', { name: 'Complete Sprint 14?' })
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Complete Sprint 14' }))
    await waitFor(() => expect(calls.some((c) => c.method === 'POST' && c.url.endsWith('/sprints/7/close') && c.body.move_to === 'backlog')).toBe(true))
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())
  })

  it('viewers read the report without Complete sprint', async () => {
    open({ role: 'viewer' })
    await screen.findByRole('img', { name: /points done/ })
    expect(screen.queryByRole('button', { name: 'Complete sprint' })).toBeNull()
  })
})
