import { describe, it, expect, beforeEach, vi } from 'vitest'
import { render, screen, fireEvent, within } from '@testing-library/svelte'
import App from '../App.svelte'
import { route } from '../app/router.svelte.js'
import { session } from '../app/session.svelte.js'

const json = (status, body) => new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })
const me = { id: 2, username: 'bob', display_name: 'Bob', is_site_admin: false }
const todo = { id: 1, name: 'To do', category: 'todo' }

let calls

const sp = (id, name, committed, completed) => ({ id, name, starts_on: '2026-11-02', ends_on: '2026-11-13', closed_at: 1, committed, completed })
const vel = (over = {}) => ({ unit: 'points', sprints: [sp(1, 'Sprint 1', 20, 18), sp(2, 'Sprint 2', 24, 20), sp(3, 'Sprint 3', 30, 31)], ...over })

function open({ role = 'viewer', velocity = () => json(200, vel()) } = {}) {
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
    const legend = screen.getByRole('list', { name: 'Legend' })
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
})
