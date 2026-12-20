import { describe, it, expect, beforeEach, vi } from 'vitest'
import { render, screen, fireEvent, waitFor } from '@testing-library/svelte'
import App from '../App.svelte'
import { route } from '../app/router.svelte.js'
import { session } from '../app/session.svelte.js'

const json = (status, body) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })
const me = { id: 2, username: 'bob', display_name: 'Bob', is_site_admin: false }
const now = Math.floor(Date.now() / 1000)
const ticket = (n, space = 'eng', over = {}) => ({
  id: 100 + n, key: `${space.toUpperCase()}-${n}`, number: n, space_key: space, title: `Ticket ${n}`, type: 'task',
  status: { id: 1, name: 'To do', category: 'todo' }, assignee: { username: 'bob', display_name: 'Bob' }, priority: 'medium',
  points: null, updated_at: now - 60, ...over,
})

let calls

function open(path, { mine = () => json(200, { tickets: [ticket(2), ticket(1, 'ops')], next_cursor: null }), spaces = [{ key: 'eng', name: 'Engineering', role: 'editor' }] } = {}) {
  session.status = 'in'
  session.user = me
  calls = []
  globalThis.fetch = vi.fn(async (url) => {
    calls.push(url)
    if (url === '/api/me') return json(200, { user: me })
    if (url.startsWith('/api/tickets/mine')) return mine(url)
    if (url === '/api/spaces') return json(200, { spaces })
    if (url === '/api/recent') return json(200, { changes: [], next_cursor: null })
    return json(404, { code: 'not_found', message: 'x' })
  })
  history.replaceState(null, '', path)
  route.path = path.split('?')[0]
  route.search = path.includes('?') ? `?${path.split('?')[1]}` : ''
  route.hash = ''
  return render(App)
}

const mineCalls = () => calls.filter((u) => u.startsWith('/api/tickets/mine'))

describe('My tickets', () => {
  beforeEach(() => {
    document.body.innerHTML = ''
  })

  it('lists the tickets assigned to you across spaces, links them, and asks for open tickets', async () => {
    open('/tickets')
    await screen.findByRole('table', { name: 'Tickets assigned to you' })
    expect(mineCalls()[0]).toBe('/api/tickets/mine?category=open')
    expect(screen.getByRole('link', { name: 'Ticket 2' }).getAttribute('href')).toBe('/s/eng/t/2')
    expect(screen.getByRole('link', { name: 'Ticket 1' }).getAttribute('href')).toBe('/s/ops/t/1')
  })

  it('changes the category and sorts from a header; Updated is the sorted column to start', async () => {
    open('/tickets')
    await screen.findByRole('table')
    expect(screen.getByRole('columnheader', { name: /Updated/ }).getAttribute('aria-sort')).toBe('descending')
    await fireEvent.change(screen.getByLabelText('Show'), { target: { value: 'done' } })
    await waitFor(() => expect(mineCalls().at(-1)).toBe('/api/tickets/mine?category=done'))
    await fireEvent.click(await screen.findByRole('button', { name: 'Key' }))
    await waitFor(() => expect(mineCalls().at(-1)).toContain('sort=key'))
  })

  it('pages with the cursor', async () => {
    open('/tickets', {
      mine: (url) => (url.includes('cursor=') ? json(200, { tickets: [ticket(1)], next_cursor: null }) : json(200, { tickets: [ticket(2)], next_cursor: 't1_1' })),
    })
    await fireEvent.click(await screen.findByRole('button', { name: 'Load more tickets' }))
    await screen.findByRole('link', { name: 'Ticket 1' })
    expect(screen.getByRole('link', { name: 'Ticket 2' })).toBeTruthy()
  })

  it('says nothing is assigned, and shows an error with Try again', async () => {
    const a = open('/tickets', { mine: () => json(200, { tickets: [], next_cursor: null }) })
    await screen.findByText(/Nothing is assigned to you/)
    a.unmount()
    let n = 0
    open('/tickets', { mine: () => (++n === 1 ? json(500, { code: 'storage', message: 'x' }) : json(200, { tickets: [ticket(1)], next_cursor: null })) })
    await screen.findByText("Couldn't load your tickets.")
    await fireEvent.click(screen.getByRole('button', { name: 'Try again' }))
    await screen.findByRole('link', { name: 'Ticket 1' })
  })
})

describe('Assigned to you on Home', () => {
  beforeEach(() => {
    document.body.innerHTML = ''
  })

  it('shows up to five open tickets with a link to all of them', async () => {
    open('/')
    const block = await screen.findByRole('region', { name: 'Assigned to you' })
    expect(block.querySelectorAll('li')).toHaveLength(2)
    expect(mineCalls()[0]).toBe('/api/tickets/mine?category=open&limit=5')
    expect(screen.getByRole('link', { name: 'All my tickets' }).getAttribute('href')).toBe('/tickets')
  })

  it('draws nothing when nothing is assigned, and an error with Try again when it fails', async () => {
    const a = open('/', { mine: () => json(200, { tickets: [], next_cursor: null }) })
    await screen.findByRole('heading', { name: 'Your spaces' })
    await waitFor(() => expect(mineCalls()).toHaveLength(1))
    await new Promise((r) => setTimeout(r, 100))
    expect(screen.queryByRole('region', { name: 'Assigned to you' })).toBeNull()
    a.unmount()
    let n = 0
    open('/', { mine: () => (++n === 1 ? json(500, { code: 'storage', message: 'x' }) : json(200, { tickets: [ticket(1)], next_cursor: null })) })
    await screen.findByText("Couldn't load your tickets.")
    await fireEvent.click(screen.getByRole('button', { name: 'Try again' }))
    await screen.findByRole('region', { name: 'Assigned to you' })
  })
})
