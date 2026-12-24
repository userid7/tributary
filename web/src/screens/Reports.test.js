import { describe, it, expect, beforeEach, vi } from 'vitest'
import { render, screen, fireEvent, within } from '@testing-library/svelte'
import App from '../App.svelte'
import { route } from '../app/router.svelte.js'
import { session } from '../app/session.svelte.js'
import { localDay, shortDay } from '../app/board.js'

const json = (status, body) => new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })
const me = { id: 2, username: 'bob', display_name: 'Bob', is_site_admin: false }
const todo = { id: 1, name: 'To do', category: 'todo' }

let calls

const sp = (id, name, committed, completed) => ({ id, name, starts_on: '2026-11-02', ends_on: '2026-11-13', closed_at: 1, committed, completed })
const vel = (over = {}) => ({ unit: 'points', sprints: [sp(1, 'Sprint 1', 20, 18), sp(2, 'Sprint 2', 24, 20), sp(3, 'Sprint 3', 30, 31)], ...over })

const flow = (n, { done = 12, empty = false } = {}) => ({
  days: Array.from({ length: n }, (_, i) => ({
    date: new Date(Date.UTC(2026, 11, 25) - (n - 1 - i) * 864e5).toISOString().slice(0, 10),
    ...(empty ? { todo: 0, in_progress: 0, done: 0 } : { todo: 18, in_progress: 7, done: done - Math.round((6 * (n - 1 - i)) / (n - 1)) }),
  })),
})
const flowDays = flow(30).days

function open({ role = 'viewer', velocity = () => json(200, vel()), flowRes = () => json(200, flow(30)) } = {}) {
  session.status = 'in'
  session.user = me
  calls = []
  globalThis.fetch = vi.fn(async (url, init) => {
    calls.push(url)
    if (url === '/api/me') return json(200, { user: me })
    if (url === '/api/spaces/eng') return json(200, { space: { key: 'eng', name: 'Engineering', role } })
    if (url === '/api/spaces/eng/tickets/settings') return json(200, { enabled: true, prefix: 'ENG' })
    if (url === '/api/spaces/eng/ticket-statuses') return json(200, { statuses: [todo] })
    if (url === '/api/spaces/eng/sprints') return json(200, { sprints: [] })
    if (url === '/api/spaces/eng/reports/velocity') return velocity()
    if (url.startsWith('/api/spaces/eng/reports/flow')) return flowRes(url)
    return json(404, { code: 'not_found', message: 'x' })
  })
  history.replaceState(null, '', '/s/eng/tickets/reports')
  route.path = '/s/eng/tickets/reports'
  route.search = ''
  return render(App)
}

describe('Reports tab', () => {
  beforeEach(() => {
    document.body.innerHTML = ''
  })

  it('is the fifth ticket tab, selected, and shows a card for each report under the Reports heading', async () => {
    open()
    expect(await screen.findByRole('heading', { level: 1, name: 'Reports' })).toBeTruthy()
    const tab = screen.getByRole('link', { name: 'Reports' })
    expect(tab.getAttribute('href')).toBe('/s/eng/tickets/reports')
    expect(tab.getAttribute('aria-current')).toBeTruthy()
    expect(screen.getByRole('heading', { level: 2, name: 'How much did we finish in each sprint?' })).toBeTruthy()
    expect(screen.getByRole('heading', { level: 2, name: 'How is work moving from to do to done?' })).toBeTruthy()
  })

  it('velocity: two bars per sprint, a summary sentence, a legend and the numbers in a table', async () => {
    const { container } = open()
    expect(await screen.findByText('Last 3 sprints: 23 points done on average, between 18 and 31.')).toBeTruthy()
    expect(container.querySelectorAll('path.bar.low').length).toBe(3)
    expect(container.querySelectorAll('path.bar.high').length).toBe(3)
    const titles = [...container.querySelectorAll('path.bar title')].map((x) => x.textContent)
    expect(titles).toContain('Sprint 3, completed: 31 points')
    expect(titles).toContain('Sprint 1, committed: 20 points')
    const svg = screen.getByRole('img', { name: /Committed and completed points per sprint/ })
    expect([...svg.querySelectorAll('text title')].map((x) => x.textContent)).toEqual(['Sprint 1', 'Sprint 2', 'Sprint 3'])
    const legend = screen.getAllByRole('list', { name: 'Legend' })[0]
    expect(within(legend).getByText('Committed')).toBeTruthy()
    expect(within(legend).getByText('Completed')).toBeTruthy()
    // The numbers are under a disclosure, in a table.
    const disclosure = container.querySelector('details.more')
    expect(disclosure.querySelector('summary').textContent).toBe('Show the numbers')
    const table = within(disclosure).getByRole('table', { name: 'Committed and completed points per sprint' })
    const body = within(table).getAllByRole('row').slice(1).map((r) => [...r.children].map((c) => c.textContent.trim()))
    expect(body).toEqual([['Sprint 1', '20', '18'], ['Sprint 2', '24', '20'], ['Sprint 3', '30', '31']])
    expect(screen.queryByText('These sprints have no points, so this counts tickets.')).toBeNull()
  })

  it('velocity: one sprint reads as a sentence about it, and a space without points counts tickets and says so', async () => {
    open({ velocity: () => json(200, vel({ unit: 'count', sprints: [sp(9, 'Sprint 9', 6, 5)] })) })
    expect(await screen.findByText('Sprint 9: 5 tickets done of 6 committed.')).toBeTruthy()
    expect(screen.getByText('These sprints have no points, so this counts tickets.')).toBeTruthy()
    expect(screen.getByRole('img', { name: /Committed and completed tickets per sprint/ })).toBeTruthy()
  })

  it('velocity: no finished sprint says so and points at the Backlog', async () => {
    open({ velocity: () => json(200, vel({ sprints: [] })) })
    expect(await screen.findByText('No finished sprints yet.')).toBeTruthy()
    expect(screen.getByText('Velocity shows up after you complete a sprint.')).toBeTruthy()
    expect(screen.getByRole('link', { name: 'Open the Backlog' }).getAttribute('href')).toBe('/s/eng/tickets/backlog')
  })

  it('velocity: an error offers Try again, which asks again', async () => {
    let n = 0
    open({ velocity: () => (n++ === 0 ? json(500, { code: 'x', message: 'boom' }) : json(200, vel())) })
    expect(await screen.findByText("Couldn't load velocity.")).toBeTruthy()
    expect(screen.getByText('Reload the page, or check that the server is running.')).toBeTruthy()
    await fireEvent.click(screen.getByRole('button', { name: 'Try again' }))
    expect(await screen.findByText(/Last 3 sprints/)).toBeTruthy()
    expect(calls.filter((u) => u === '/api/spaces/eng/reports/velocity').length).toBe(2)
  })

  it('flow: three stacked bands, a summary of now and of the change in Done, a legend and the numbers', async () => {
    const { container } = open()
    expect(await screen.findByText('Now: 18 to do, 7 in progress, 12 done. Done grew by 6 in the last 30 days.')).toBeTruthy()
    expect(calls).toContain(`/api/spaces/eng/reports/flow?days=30&today=${localDay()}`)
    expect([...container.querySelectorAll('path.area')].map((p) => p.classList[1])).toEqual(['high', 'mid', 'low'])
    for (const p of container.querySelectorAll('path.area')) expect(p.getAttribute('d')).toMatch(/^M.*Z$/)
    expect(screen.getByRole('img', { name: /Tickets per status over the last 30 days/ })).toBeTruthy()
    const legend = screen.getAllByRole('list', { name: 'Legend' }).at(-1)
    expect(within(legend).getAllByRole('listitem').map((x) => x.textContent.trim())).toEqual(['To do', 'In progress', 'Done'])
    // The numbers, newest day first.
    const table = screen.getByRole('table', { name: 'Tickets per status over the last 30 days' })
    const body = within(table).getAllByRole('row').slice(1).map((r) => [...r.children].map((c) => c.textContent.trim()))
    expect(body[0]).toEqual([shortDay(flowDays.at(-1).date), '18', '7', '12'])
    expect(body.length).toBe(30)
  })

  it('flow: the time range is a choice of 14, 30 or 90 days, and a new one asks again and keeps the chart meanwhile', async () => {
    let release
    const gate = new Promise((r) => (release = r))
    let n = 0
    const { container } = open({ flowRes: async () => (n++ === 0 ? json(200, flow(30)) : (await gate, json(200, flow(14, { done: 20 })))) })
    await screen.findByText(/Done grew by 6 in the last 30 days/)
    const group = screen.getByRole('radiogroup', { name: 'Time range' })
    expect(within(group).getAllByRole('radio').map((r) => r.textContent.trim())).toEqual(['14 days', '30 days', '90 days'])
    expect(within(group).getByRole('radio', { name: '30 days' }).getAttribute('aria-checked')).toBe('true')
    await fireEvent.click(within(group).getByRole('radio', { name: '14 days' }))
    expect(calls.some((u) => u.startsWith('/api/spaces/eng/reports/flow?days=14&today='))).toBe(true)
    // While the new numbers load, the old chart stays and the card says it is updating.
    expect(container.querySelectorAll('path.area').length).toBe(3)
    expect(screen.getByRole('status').textContent).toBe('Updating…')
    release()
    expect(await screen.findByText(/in the last 14 days/)).toBeTruthy()
    expect(screen.queryByRole('status')).toBeNull()
    expect(within(screen.getByRole('radiogroup', { name: 'Time range' })).getByRole('radio', { name: '14 days' }).getAttribute('aria-checked')).toBe('true')
  })

  it('flow: asks again without the browser day when the server finds the clock a day off', async () => {
    open({ flowRes: (url) => (url.includes('today=') ? json(400, { code: 'bad_request', message: "today must be within one day of the server's date, 2026-12-24." }) : json(200, flow(30))) })
    await screen.findByText(/Done grew by 6/)
    const urls = calls.filter((u) => u.includes('/reports/flow'))
    expect(urls).toEqual([`/api/spaces/eng/reports/flow?days=30&today=${localDay()}`, '/api/spaces/eng/reports/flow?days=30'])
  })

  it('flow: a space with no tickets says so, and an error offers Try again while velocity still shows', async () => {
    let n = 0
    open({ flowRes: () => (n++ === 0 ? json(500, { code: 'x', message: 'boom' }) : json(200, flow(30, { empty: true }))) })
    expect(await screen.findByText("Couldn't load the flow.")).toBeTruthy()
    expect(await screen.findByText(/Last 3 sprints/)).toBeTruthy()
    await fireEvent.click(screen.getByRole('button', { name: 'Try again' }))
    expect(await screen.findByText('No tickets yet.')).toBeTruthy()
    expect(screen.getByText('The chart fills in as tickets are created and move through the statuses.')).toBeTruthy()
  })
})
