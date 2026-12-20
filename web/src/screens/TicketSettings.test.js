import { describe, it, expect, beforeEach, vi } from 'vitest'
import { render, screen, fireEvent, waitFor, within } from '@testing-library/svelte'
import App from '../App.svelte'
import { route } from '../app/router.svelte.js'
import { session } from '../app/session.svelte.js'
import { clearToasts } from '../ui/toast.svelte.js'

const json = (status, body) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })
const me = { id: 2, username: 'bob', display_name: 'Bob', is_site_admin: false }

const fresh = () => [
  { id: 1, name: 'To do', category: 'todo', position: 0 },
  { id: 2, name: 'In progress', category: 'in_progress', position: 1 },
  { id: 4, name: 'Done', category: 'done', position: 2 },
]

let sent
let state

function open({ role = 'admin', enabled = true, prefix = 'ENG', hasTickets = false, handler = () => undefined } = {}) {
  session.status = 'in'
  session.user = me
  sent = []
  state = { enabled, prefix, statuses: fresh() }
  globalThis.fetch = vi.fn(async (url, init = {}) => {
    const method = init.method ?? 'GET'
    const body = init.body ? JSON.parse(init.body) : undefined
    if (url === '/api/me') return json(200, { user: me })
    if (url === '/api/spaces/eng') return json(200, { space: { key: 'eng', name: 'Engineering', description: '', role } })
    if (method !== 'GET') sent.push({ method, url, body })
    const custom = handler(url, method, body)
    if (custom) return custom
    if (url === '/api/spaces/eng/tickets/settings' && method === 'GET') return json(200, { enabled: state.enabled, prefix: state.prefix })
    if (url === '/api/spaces/eng/tickets/settings') {
      if (body.enabled !== undefined) state.enabled = body.enabled
      if (body.prefix !== undefined) state.prefix = body.prefix
      return json(200, { enabled: state.enabled, prefix: state.prefix })
    }
    if (url === '/api/spaces/eng/tickets?limit=1') return json(200, { tickets: hasTickets ? [{ id: 1 }] : [], next_cursor: null })
    if (url === '/api/spaces/eng/ticket-statuses' && method === 'GET') return json(200, { statuses: state.statuses })
    if (url === '/api/spaces/eng/ticket-statuses') {
      const s = { id: 9, name: body.name, category: body.category, position: 3 }
      state.statuses.push(s)
      return json(201, { status: s })
    }
    if (url === '/api/spaces/eng/ticket-statuses/order') {
      state.statuses = body.ids.map((id) => state.statuses.find((s) => s.id === id))
      return json(200, { statuses: state.statuses })
    }
    if (url.startsWith('/api/spaces/eng/ticket-statuses/') && method === 'PATCH') {
      const s = { ...state.statuses.find((x) => x.id === Number(url.split('/').pop())), ...body }
      state.statuses = state.statuses.map((x) => (x.id === s.id ? s : x))
      return json(200, { status: s })
    }
    if (url.startsWith('/api/spaces/eng/ticket-statuses/') && method === 'DELETE') {
      state.statuses = state.statuses.filter((x) => x.id !== Number(url.split('/').pop().split('?')[0]))
      return json(200, { ok: true })
    }
    return json(404, { code: 'not_found', message: 'x' })
  })
  history.replaceState(null, '', '/s/eng/settings/tickets')
  route.path = '/s/eng/settings/tickets'
  route.search = ''
  route.hash = ''
  return render(App)
}

describe('Space settings: Tickets', () => {
  beforeEach(() => {
    clearToasts()
    document.body.innerHTML = ''
  })

  it('is a tab for space admins only', async () => {
    const a = open()
    expect(await screen.findByRole('link', { name: 'Tickets' })).toBeTruthy()
    await screen.findByRole('switch', { name: 'Tickets in this space' })
    a.unmount()
    open({ role: 'editor' })
    await screen.findByRole('heading', { name: 'Space settings' })
    expect(screen.queryByRole('link', { name: 'Tickets' })).toBeNull()
    expect(screen.queryByRole('switch')).toBeNull()
  })

  it('turns tickets on and off with PUT, and puts the switch back when that fails', async () => {
    open({ enabled: false, prefix: null })
    const sw = await screen.findByRole('switch', { name: 'Tickets in this space' })
    expect(sw.getAttribute('aria-checked')).toBe('false')
    expect(screen.getByText('Turn tickets on to manage statuses.')).toBeTruthy()
    await fireEvent.click(sw)
    await waitFor(() => expect(sent[0]).toEqual({ method: 'PUT', url: '/api/spaces/eng/tickets/settings', body: { enabled: true } }))
    await screen.findByRole('list')
    expect(sw.getAttribute('aria-checked')).toBe('true')
  })

  it('shows the switch back off with a message when saving it fails', async () => {
    open({ enabled: false, prefix: null, handler: (url, method) => (method === 'PUT' ? json(500, { code: 'storage', message: 'x' }) : undefined) })
    const sw = await screen.findByRole('switch')
    await fireEvent.click(sw)
    await screen.findByText(/Not saved, so the switch is back where it was/)
    expect(sw.getAttribute('aria-checked')).toBe('false')
  })

  it('saves the prefix, shows a refusal, and locks the prefix once tickets exist', async () => {
    const a = open({ handler: (url, method, body) => (body?.prefix === 'BAD' ? json(422, { code: 'invalid', message: 'The prefix is 2 to 10 capital letters or digits.' }) : undefined) })
    const input = await screen.findByLabelText('Ticket prefix')
    await fireEvent.input(input, { target: { value: 'BAD' } })
    await fireEvent.click(screen.getByRole('button', { name: 'Save prefix' }))
    await screen.findByText('The prefix is 2 to 10 capital letters or digits.')
    await fireEvent.input(input, { target: { value: 'WEB' } })
    await fireEvent.click(screen.getByRole('button', { name: 'Save prefix' }))
    await waitFor(() => expect(sent.at(-1).body).toEqual({ prefix: 'WEB' }))
    a.unmount()
    open({ hasTickets: true })
    const locked = await screen.findByLabelText('Ticket prefix')
    expect(locked.disabled).toBe(true)
    expect(screen.getByText(/fixed because this space has tickets/)).toBeTruthy()
    expect(screen.queryByRole('button', { name: 'Save prefix' })).toBeNull()
  })

  it('adds a status, and asks for a name first', async () => {
    open()
    await screen.findByRole('list')
    await fireEvent.click(screen.getByRole('button', { name: 'Add status' }))
    await screen.findByText('Enter a name for the status.')
    await fireEvent.input(screen.getAllByLabelText('Name').at(-1), { target: { value: 'Blocked' } })
    const cat = screen.getAllByLabelText('Category').at(-1)
    await fireEvent.change(cat, { target: { value: 'in_progress' } })
    await fireEvent.click(screen.getByRole('button', { name: 'Add status' }))
    await waitFor(() => expect(sent.at(-1).body).toEqual({ name: 'Blocked', category: 'in_progress' }))
    await screen.findByRole('button', { name: 'Move up Blocked' })
  })

  it('moves a status up and down with buttons and sends the whole order', async () => {
    open()
    await screen.findByRole('list')
    expect(screen.getByRole('button', { name: 'Move up To do' }).disabled).toBe(true)
    await fireEvent.click(screen.getByRole('button', { name: 'Move down To do' }))
    await waitFor(() => expect(sent.at(-1)).toEqual({ method: 'POST', url: '/api/spaces/eng/ticket-statuses/order', body: { ids: [2, 1, 4] } }))
    await waitFor(() => expect(screen.getByRole('button', { name: 'Move up To do' }).disabled).toBe(false))
  })

  it('renames a status and changes its category', async () => {
    open()
    await screen.findByRole('list')
    await fireEvent.click(screen.getByRole('button', { name: 'Edit In progress' }))
    const form = screen.getByRole('button', { name: 'Save' }).closest('form')
    await fireEvent.input(within(form).getByLabelText('Name'), { target: { value: 'Doing' } })
    await fireEvent.click(within(form).getByRole('button', { name: 'Save' }))
    await waitFor(() => expect(sent.at(-1)).toEqual({ method: 'PATCH', url: '/api/spaces/eng/ticket-statuses/2', body: { name: 'Doing', category: 'in_progress' } }))
    await screen.findByRole('button', { name: 'Edit Doing' })
  })

  it('deletes a status with a move-to choice, and shows the server reason when refused', async () => {
    open({ handler: (url, method) => (method === 'DELETE' && url.includes('/4?') ? json(422, { code: 'invalid', message: 'A space needs at least one Done status.' }) : undefined) })
    await screen.findByRole('list')
    await fireEvent.click(screen.getByRole('button', { name: 'Delete Done' }))
    await fireEvent.click(screen.getByRole('button', { name: 'Delete status' }))
    await screen.findByText('A space needs at least one Done status.')
    await fireEvent.click(screen.getByRole('button', { name: 'Cancel' }))
    await fireEvent.click(screen.getByRole('button', { name: 'Delete In progress' }))
    expect(screen.getByLabelText("Move this status's tickets to").value).toBe('1')
    await fireEvent.click(screen.getByRole('button', { name: 'Delete status' }))
    await waitFor(() => expect(sent.at(-1)).toEqual({ method: 'DELETE', url: '/api/spaces/eng/ticket-statuses/2?move_to=1', body: undefined }))
  })

  it('shows an error with Try again when the settings cannot be read', async () => {
    let n = 0
    open({ handler: (url, method) => (url === '/api/spaces/eng/tickets/settings' && method === 'GET' && ++n === 1 ? json(500, { code: 'storage', message: 'x' }) : undefined) })
    await screen.findByText("Couldn't load the ticket settings.")
    await fireEvent.click(screen.getByRole('button', { name: 'Try again' }))
    await screen.findByRole('switch')
  })
})
