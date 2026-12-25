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

const fieldsAtStart = () => [
  { id: 11, name: 'Environment', kind: 'select', options: ['dev', 'prod'], position: 0 },
  { id: 12, name: 'Estimate', kind: 'number', options: [], position: 1 },
]

let sent
let state

function open({ role = 'admin', enabled = true, prefix = 'ENG', hasTickets = false, handler = () => undefined } = {}) {
  session.status = 'in'
  session.user = me
  sent = []
  state = { enabled, prefix, statuses: fresh(), fields: fieldsAtStart() }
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
    if (url === '/api/spaces/eng/ticket-fields' && method === 'GET') return json(200, { fields: state.fields })
    if (url === '/api/spaces/eng/ticket-fields' && method === 'POST') {
      const f = { id: 20 + state.fields.length, name: body.name, kind: body.kind, options: body.options, position: state.fields.length }
      state.fields.push(f)
      return json(201, { field: f })
    }
    if (url === '/api/spaces/eng/ticket-fields/order') {
      state.fields = body.ids.map((id) => state.fields.find((f) => f.id === id))
      return json(200, { fields: state.fields })
    }
    if (url.startsWith('/api/spaces/eng/ticket-fields/') && method === 'PATCH') {
      const f = { ...state.fields.find((x) => x.id === Number(url.split('/').pop())), ...body }
      state.fields = state.fields.map((x) => (x.id === f.id ? f : x))
      return json(200, { field: f })
    }
    if (url.startsWith('/api/spaces/eng/ticket-fields/') && method === 'DELETE') {
      state.fields = state.fields.filter((x) => x.id !== Number(url.split('/').pop().split('?')[0]))
      return json(200, { ok: true, values_removed: 7 })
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
    await screen.findByRole('list', { name: 'Statuses' })
    expect(sw.getAttribute('aria-checked')).toBe('true')
  })

  it('shows the prefix the server chose as the field value once tickets are on', async () => {
    open({
      enabled: false,
      prefix: null,
      handler: (url, method, body) => {
        if (method === 'PUT' && body?.enabled) {
          state.enabled = true
          state.prefix = 'ENG'
        }
      },
    })
    const field = await screen.findByLabelText('Ticket prefix')
    expect(field.value).toBe('')
    await fireEvent.click(await screen.findByRole('switch', { name: 'Tickets in this space' }))
    await screen.findByRole('list', { name: 'Statuses' })
    expect(screen.getByLabelText('Ticket prefix').value).toBe('ENG')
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
    // A fixed value is text, not a disabled input (DESIGN 5.10).
    expect(locked.tagName).toBe('DIV')
    expect(locked.textContent.trim()).toBe('ENG')
    expect(screen.getByText(/fixed because this space has tickets/)).toBeTruthy()
    expect(screen.queryByRole('button', { name: 'Save prefix' })).toBeNull()
  })

  it('Move up and Move down keep focus on the moved row (F4)', async () => {
    // A browser drops focus when the busy button disables; happy-dom does not, so do it mid-request.
    open({
      handler: (url, method) => {
        const el = document.activeElement
        if (method === 'POST' && el?.tagName === 'BUTTON') {
          el.disabled = false
          el.blur()
        }
      },
    })
    await screen.findByRole('list', { name: 'Statuses' })
    const press = async (name) => {
      const b = screen.getByRole('button', { name })
      b.focus()
      await fireEvent.click(b)
    }
    const at = (name) => waitFor(() => expect(document.activeElement).toBe(screen.getByRole('button', { name })))
    await press('Move up Done')
    await at('Move up Done')
    await press('Move up Done')
    await at('Move down Done') // now first: Move up is off
    await press('Move up Estimate')
    await at('Move down Estimate')
  })

  it('a status edit opens in its name field and closes back on its Edit button', async () => {
    open()
    await screen.findByRole('list', { name: 'Statuses' })
    const edit = screen.getByRole('button', { name: 'Edit To do' })
    await fireEvent.click(edit)
    await waitFor(() => expect(document.activeElement.value).toBe('To do'))
    document.activeElement.blur()
    const strip = screen.getByRole('button', { name: 'Cancel' })
    await fireEvent.click(strip)
    await waitFor(() => expect(document.activeElement).toBe(edit))
  })

  it('adds a status, and asks for a name first', async () => {
    open()
    await screen.findByRole('list', { name: 'Statuses' })
    await fireEvent.click(screen.getByRole('button', { name: 'Add status' }))
    await screen.findByText('Enter a name for the status.')
    const statusesSection = screen.getByRole('region', { name: 'Statuses' })
    await fireEvent.input(within(statusesSection).getAllByLabelText('Name').at(-1), { target: { value: 'Blocked' } })
    const cat = within(statusesSection).getAllByLabelText('Category').at(-1)
    await fireEvent.change(cat, { target: { value: 'in_progress' } })
    await fireEvent.click(screen.getByRole('button', { name: 'Add status' }))
    await waitFor(() => expect(sent.at(-1).body).toEqual({ name: 'Blocked', category: 'in_progress' }))
    await screen.findByRole('button', { name: 'Move up Blocked' })
  })

  it('moves a status up and down with buttons and sends the whole order', async () => {
    open()
    await screen.findByRole('list', { name: 'Statuses' })
    expect(screen.getByRole('button', { name: 'Move up To do' }).disabled).toBe(true)
    await fireEvent.click(screen.getByRole('button', { name: 'Move down To do' }))
    await waitFor(() => expect(sent.at(-1)).toEqual({ method: 'POST', url: '/api/spaces/eng/ticket-statuses/order', body: { ids: [2, 1, 4] } }))
    await waitFor(() => expect(screen.getByRole('button', { name: 'Move up To do' }).disabled).toBe(false))
  })

  it('renames a status and changes its category', async () => {
    open()
    await screen.findByRole('list', { name: 'Statuses' })
    await fireEvent.click(screen.getByRole('button', { name: 'Edit In progress' }))
    const form = screen.getByRole('button', { name: 'Save' }).closest('form')
    await fireEvent.input(within(form).getByLabelText('Name'), { target: { value: 'Doing' } })
    await fireEvent.click(within(form).getByRole('button', { name: 'Save' }))
    await waitFor(() => expect(sent.at(-1)).toEqual({ method: 'PATCH', url: '/api/spaces/eng/ticket-statuses/2', body: { name: 'Doing', category: 'in_progress' } }))
    await screen.findByRole('button', { name: 'Edit Doing' })
  })

  it('deletes a status with a move-to choice, and shows the server reason when refused', async () => {
    open({ handler: (url, method) => (method === 'DELETE' && url.includes('/4?') ? json(422, { code: 'invalid', message: 'A space needs at least one Done status.' }) : undefined) })
    await screen.findByRole('list', { name: 'Statuses' })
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

  describe('custom fields', () => {
    const section = async () => within(await screen.findByRole('region', { name: 'Custom fields' }))

    it('lists the fields in order with their kind and options, and says so when there are none', async () => {
      const a = open()
      const fields = await section()
      const rows = within(await fields.findByRole('list', { name: 'Custom fields' })).getAllByRole('listitem')
      expect(rows[0].textContent).toContain('Environment')
      expect(rows[0].textContent).toContain('Select')
      expect(rows[0].textContent).toContain('dev')
      expect(rows[1].textContent).toContain('Number')
      a.unmount()
      document.body.innerHTML = ''
      open()
      state.fields = []
      const again = within(await screen.findByRole('region', { name: 'Custom fields' }))
      await again.findByText('No custom fields yet. Add one below.')
      expect(again.queryByRole('list')).toBeNull()
    })

    it('adds a text field, adds a select with its options, and asks for a name and options first', async () => {
      open()
      const f = await section()
      await f.findByRole('list', { name: 'Custom fields' })
      await fireEvent.click(f.getByRole('button', { name: 'Add field' }))
      await f.findByText('Enter a name for the field.')
      expect(sent).toEqual([])
      await fireEvent.input(f.getAllByLabelText('Name').at(-1), { target: { value: 'Customer' } })
      await fireEvent.click(f.getByRole('button', { name: 'Add field' }))
      await waitFor(() => expect(sent.at(-1)).toEqual({ method: 'POST', url: '/api/spaces/eng/ticket-fields', body: { name: 'Customer', kind: 'text', options: [] } }))
      await f.findByRole('button', { name: 'Move up Customer' })
      await fireEvent.input(f.getAllByLabelText('Name').at(-1), { target: { value: 'Risk' } })
      await fireEvent.change(f.getByLabelText('Kind'), { target: { value: 'select' } })
      await fireEvent.click(f.getByRole('button', { name: 'Add field' }))
      await f.findByText('Add at least one option.')
      await fireEvent.input(f.getByLabelText('Options'), { target: { value: 'low\n\n high \n' } })
      await fireEvent.click(f.getByRole('button', { name: 'Add field' }))
      await waitFor(() => expect(sent.at(-1).body).toEqual({ name: 'Risk', kind: 'select', options: ['low', 'high'] }))
      await f.findByRole('button', { name: 'Move up Risk' })
    })

    it('shows the server reason when adding is refused', async () => {
      open({ handler: (url, method) => (url === '/api/spaces/eng/ticket-fields' && method === 'POST' ? json(422, { code: 'invalid', message: 'A field with that name already exists.' }) : undefined) })
      const f = await section()
      await f.findByRole('list', { name: 'Custom fields' })
      await fireEvent.input(f.getAllByLabelText('Name').at(-1), { target: { value: 'environment' } })
      await fireEvent.click(f.getByRole('button', { name: 'Add field' }))
      await f.findByText('A field with that name already exists.')
    })

    it('moves a field up and down and sends the whole order', async () => {
      open()
      const f = await section()
      await f.findByRole('list', { name: 'Custom fields' })
      expect(f.getByRole('button', { name: 'Move up Environment' }).disabled).toBe(true)
      expect(f.getByRole('button', { name: 'Move down Estimate' }).disabled).toBe(true)
      await fireEvent.click(f.getByRole('button', { name: 'Move down Environment' }))
      await waitFor(() => expect(sent.at(-1)).toEqual({ method: 'POST', url: '/api/spaces/eng/ticket-fields/order', body: { ids: [12, 11] } }))
      await waitFor(() => expect(f.getByRole('button', { name: 'Move up Environment' }).disabled).toBe(false))
    })

    it('renames a field and edits the options of a select, but not the kind', async () => {
      open()
      const f = await section()
      await fireEvent.click(await f.findByRole('button', { name: 'Edit Estimate' }))
      expect(f.getByText('The kind cannot change after the field is added.')).toBeTruthy()
      const strip = () => within(f.getByRole('button', { name: 'Save' }).closest('form'))
      await fireEvent.input(strip().getByLabelText('Name'), { target: { value: 'Size' } })
      await fireEvent.click(f.getByRole('button', { name: 'Save' }))
      await waitFor(() => expect(sent.at(-1)).toEqual({ method: 'PATCH', url: '/api/spaces/eng/ticket-fields/12', body: { name: 'Size' } }))
      await fireEvent.click(await f.findByRole('button', { name: 'Edit Environment' }))
      await fireEvent.input(f.getByLabelText('Options'), { target: { value: 'dev\nstaging\nprod' } })
      await fireEvent.click(f.getByRole('button', { name: 'Save' }))
      await waitFor(() => expect(sent.at(-1).body).toEqual({ name: 'Environment', options: ['dev', 'staging', 'prod'] }))
      await f.findByText('staging')
    })

    it('shows the server reason when a select option still in use is removed', async () => {
      open({ handler: (url, method) => (url === '/api/spaces/eng/ticket-fields/11' && method === 'PATCH' ? json(422, { code: 'invalid', message: 'prod is still used by tickets.' }) : undefined) })
      const f = await section()
      await fireEvent.click(await f.findByRole('button', { name: 'Edit Environment' }))
      await fireEvent.input(f.getByLabelText('Options'), { target: { value: 'dev' } })
      await fireEvent.click(f.getByRole('button', { name: 'Save' }))
      await f.findByText('prod is still used by tickets.')
    })

    it('deletes a field only after a confirm that says its values go, and Cancel keeps it', async () => {
      open()
      const f = await section()
      await fireEvent.click(await f.findByRole('button', { name: 'Delete Estimate' }))
      expect(f.getByText(/Its value is removed from every ticket/)).toBeTruthy()
      expect(sent).toEqual([])
      await fireEvent.click(f.getByRole('button', { name: 'Cancel' }))
      expect(f.queryByText(/Its value is removed/)).toBeNull()
      await fireEvent.click(f.getByRole('button', { name: 'Delete Estimate' }))
      await fireEvent.click(f.getByRole('button', { name: 'Delete field and values' }))
      await waitFor(() => expect(sent.at(-1)).toEqual({ method: 'DELETE', url: '/api/spaces/eng/ticket-fields/12?confirm=true', body: undefined }))
      await screen.findByText('Field deleted. 7 values removed.')
      await waitFor(() => expect(f.queryByRole('button', { name: 'Delete Estimate' })).toBeNull())
    })

    it('says so when the fields cannot be loaded, and Try again loads them', async () => {
      let n = 0
      open({ handler: (url, method) => (url === '/api/spaces/eng/ticket-fields' && method === 'GET' && ++n === 1 ? json(500, { code: 'storage', message: 'x' }) : undefined) })
      await screen.findByText("Couldn't load the custom fields.")
      await fireEvent.click(screen.getAllByRole('button', { name: 'Try again' }).at(-1))
      await screen.findByRole('list', { name: 'Custom fields' })
    })

    it('is off with a line while tickets are off', async () => {
      open({ enabled: false, prefix: null })
      await screen.findByText('Turn tickets on to manage custom fields.')
    })
  })
})
