import { describe, it, expect, beforeEach, vi } from 'vitest'
import { render, screen } from '@testing-library/svelte'
import App from '../App.svelte'
import { route } from '../app/router.svelte.js'
import { session } from '../app/session.svelte.js'

const json = (status, body) => new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })
const me = { id: 2, username: 'bob', display_name: 'Bob', is_site_admin: false }
const todo = { id: 1, name: 'To do', category: 'todo' }

let calls

function open({ role = 'viewer' } = {}) {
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
})
