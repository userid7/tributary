import { describe, it, expect, beforeEach, vi } from 'vitest'
import { render, screen, fireEvent, waitFor, within } from '@testing-library/svelte'
import App from '../App.svelte'
import { route } from '../app/router.svelte.js'
import { session } from '../app/session.svelte.js'
import { narrow } from '../app/viewport.svelte.js'

const json = (status, body) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })
const me = { id: 2, username: 'bob', display_name: 'Bob', is_site_admin: false }
const now = Math.floor(Date.now() / 1000)

const statuses = [
  { id: 1, name: 'To do', category: 'todo', position: 0 },
  { id: 2, name: 'In progress', category: 'in_progress', position: 1 },
  { id: 4, name: 'Done', category: 'done', position: 3 },
]
const ticket = (n, over = {}) => ({
  id: 100 + n,
  key: `ENG-${n}`,
  number: n,
  space_key: 'eng',
  title: `Ticket ${n}`,
  type: 'task',
  status: { id: 1, name: 'To do', category: 'todo' },
  assignee: null,
  priority: 'medium',
  labels: [],
  due: null,
  points: null,
  updated_at: now - 60,
  ...over,
})

let calls

// `list(url)` answers the ticket list; the rest of the space calls are built in.
function open({ role = 'editor', enabled = true, list = () => json(200, { tickets: [ticket(2), ticket(1)], next_cursor: null }), search = '', fields = [] } = {}) {
  session.status = 'in'
  session.user = me
  calls = []
  globalThis.fetch = vi.fn(async (url) => {
    calls.push(url)
    if (url === '/api/me') return json(200, { user: me })
    if (url === '/api/spaces/eng') return json(200, { space: { key: 'eng', name: 'Engineering', role } })
    if (url === '/api/spaces/eng/tickets/settings') return json(200, { enabled, prefix: 'ENG' })
    if (url === '/api/spaces/eng/ticket-statuses') return json(200, { statuses })
    if (url === '/api/spaces/eng/ticket-fields') return json(200, { fields })
    if (url === '/api/spaces/eng/tickets' || url.startsWith('/api/spaces/eng/tickets?')) return list(url)
    return json(404, { code: 'not_found', message: 'x' })
  })
  history.replaceState(null, '', `/s/eng/tickets${search}`)
  route.path = '/s/eng/tickets'
  route.search = search
  return render(App)
}

// The epic filter reads the epics once (`type=epic&sort=key`); the rest are list requests.
const listCalls = () => calls.filter((u) => (u === '/api/spaces/eng/tickets' || u.startsWith('/api/spaces/eng/tickets?')) && !u.startsWith('/api/spaces/eng/tickets?type=epic&sort=key'))

describe('Ticket list', () => {
  beforeEach(() => {
    document.body.innerHTML = ''
  })

  it('lists open tickets as a table with links, lozenges and a sorted column', async () => {
    open({ list: () => json(200, { tickets: [ticket(2, { assignee: { username: 'rina', display_name: 'Rina Putri' }, points: 3, priority: 'high' }), ticket(1)], next_cursor: null }) })
    const table = await screen.findByRole('table', { name: 'Tickets' })
    expect(table).toBeTruthy()
    expect(listCalls()[0]).toBe('/api/spaces/eng/tickets?category=open')
    expect(screen.getByRole('link', { name: 'Ticket 2' }).getAttribute('href')).toBe('/s/eng/t/2')
    expect(screen.getByText('Rina Putri')).toBeTruthy()
    expect(screen.getByRole('img', { name: 'High priority' })).toBeTruthy()
    expect(within(table).getByText('High')).toBeTruthy() // the word beside the glyph
    expect(screen.getAllByText('To do').length).toBeGreaterThan(0)
    expect(screen.getByRole('columnheader', { name: /Key/ }).getAttribute('aria-sort')).toBe('none')
  })

  it('under 800 px each ticket is one compact row: key, title, status, person and priority, no Points', async () => {
    narrow.on = true
    try {
      open({ list: () => json(200, { tickets: [ticket(2, { assignee: { username: 'rina', display_name: 'Rina Putri' }, points: 3, priority: 'high' }), ticket(1)], next_cursor: null }) })
      const list = await screen.findByRole('list', { name: 'Tickets' })
      expect(screen.queryByRole('table')).toBeNull()
      expect(screen.queryByRole('columnheader')).toBeNull()
      expect(screen.queryByText('Points')).toBeNull()
      const rows = within(list).getAllByRole('listitem')
      expect(rows).toHaveLength(2)
      const first = within(rows[0])
      expect(first.getByText('ENG-2')).toBeTruthy()
      expect(first.getByRole('link', { name: 'Ticket 2' }).getAttribute('href')).toBe('/s/eng/t/2')
      expect(first.getByText('To do')).toBeTruthy()
      expect(first.getByRole('img', { name: 'Rina Putri' })).toBeTruthy()
      expect(first.getByRole('img', { name: 'High priority' })).toBeTruthy()
      expect(first.getByText('High')).toBeTruthy()
      expect(first.queryByText('3')).toBeNull() // points stay on the ticket
      expect(within(rows[1]).getByRole('img', { name: 'Unassigned' }).textContent).toBe('')
      expect(within(rows[1]).queryByText('Medium')).toBeNull()
      // No check boxes until Select, beside Filters, is pressed (DESIGN 7.1 P7).
      expect(screen.queryAllByRole('checkbox')).toHaveLength(0)
      const pick = await screen.findByRole('button', { name: 'Select' })
      await fireEvent.click(pick)
      expect(pick.getAttribute('aria-pressed')).toBe('true')
      expect(screen.getAllByRole('checkbox')).toHaveLength(2)
      await fireEvent.click(pick)
      expect(screen.queryAllByRole('checkbox')).toHaveLength(0)
    } finally {
      narrow.on = false
    }
  })

  it('a filter goes into the address and the request; a header click sorts and flips', async () => {
    open()
    await screen.findByRole('table')
    await fireEvent.change(screen.getByLabelText('Assignee'), { target: { value: 'me' } })
    await waitFor(() => expect(listCalls().at(-1)).toBe('/api/spaces/eng/tickets?category=open&assignee=me'))
    expect(location.search).toBe('?assignee=me')
    await fireEvent.click(screen.getByRole('button', { name: 'Updated' }))
    await waitFor(() => expect(listCalls().at(-1)).toContain('sort=updated'))
    await fireEvent.click(screen.getByRole('button', { name: /Updated/ }))
    await waitFor(() => expect(listCalls().at(-1)).toContain('order=asc'))
    expect(screen.getByRole('columnheader', { name: /Updated/ }).getAttribute('aria-sort')).toBe('ascending')
  })

  it('shows all tickets without a category, and Clear filters goes back to open', async () => {
    open()
    await screen.findByRole('table')
    await fireEvent.change(screen.getByLabelText('Show'), { target: { value: 'all' } })
    await waitFor(() => expect(listCalls().at(-1)).toBe('/api/spaces/eng/tickets'))
    await fireEvent.click(await screen.findByRole('button', { name: 'Clear filters' }))
    await waitFor(() => expect(listCalls().at(-1)).toBe('/api/spaces/eng/tickets?category=open'))
  })

  it('pages with the cursor and keeps the rows', async () => {
    open({
      list: (url) =>
        url.includes('cursor=t1_1')
          ? json(200, { tickets: [ticket(1)], next_cursor: null })
          : json(200, { tickets: [ticket(2)], next_cursor: 't1_1' }),
    })
    await screen.findByRole('link', { name: 'Ticket 2' })
    await fireEvent.click(screen.getByRole('button', { name: 'Load more tickets' }))
    await screen.findByRole('link', { name: 'Ticket 1' })
    expect(screen.getByRole('link', { name: 'Ticket 2' })).toBeTruthy()
    expect(screen.queryByRole('button', { name: 'Load more tickets' })).toBeNull()
  })

  it('says what is missing: none yet (editor and viewer), none match, and a filter the server refused', async () => {
    const none = () => json(200, { tickets: [], next_cursor: null })
    const a = open({ list: none })
    await screen.findByText('No tickets yet.')
    expect(screen.getByText(/Create the first one/)).toBeTruthy()
    a.unmount()
    const b = open({ role: 'viewer', list: none })
    await screen.findByText(/An editor of this space can create the first one/)
    b.unmount()
    const c = open({ list: none, search: '?type=bug' })
    await screen.findByText('No tickets match these filters.')
    c.unmount()
    open({ list: () => json(422, { code: 'invalid', message: 'There is no such person.' }), search: '?assignee=zed' })
    await screen.findByText(/There is no such person\./)
    expect(within(screen.getByRole('alert')).getByRole('button', { name: 'Clear filters' })).toBeTruthy()
  })

  it('shows loading, then an error with Try again that asks again', async () => {
    let n = 0
    open({ list: () => (++n === 1 ? json(500, { code: 'storage', message: 'x' }) : json(200, { tickets: [ticket(1)], next_cursor: null })) })
    await screen.findByText("Couldn't load tickets.")
    await fireEvent.click(screen.getByRole('button', { name: 'Try again' }))
    await screen.findByRole('link', { name: 'Ticket 1' })
  })

  it('tells admins to turn tickets on, with the settings link, and others who can', async () => {
    const a = open({ role: 'admin', enabled: false })
    await screen.findByText('Tickets are off in this space.')
    expect(screen.getByRole('link', { name: 'Open ticket settings' }).getAttribute('href')).toBe('/s/eng/settings/tickets')
    expect(listCalls()).toHaveLength(0)
    a.unmount()
    open({ role: 'editor', enabled: false })
    await screen.findByText(/A space admin can turn them on/)
    expect(screen.queryByRole('link', { name: 'Open ticket settings' })).toBeNull()
  })

  describe('custom fields', () => {
    const fields = [
      { id: 11, name: 'Environment', kind: 'select', options: ['dev', 'prod'], position: 0 },
      { id: 12, name: 'Estimate', kind: 'number', options: [], position: 1 },
      { id: 14, name: 'Release date', kind: 'date', options: [], position: 2 },
    ]
    const detailCalls = () => calls.filter((u) => /\/tickets\/\d+$/.test(u))
    const fv = (id, name, kind, value) => ({ id, name, kind, value })
    const withValues = () =>
      json(200, {
        tickets: [
          ticket(2, { fields: [fv(11, 'Environment', 'select', 'prod'), fv(12, 'Estimate', 'number', 3.5)] }),
          ticket(1, { fields: [fv(12, 'Estimate', 'number', 8)] }),
        ],
        next_cursor: null,
      })

    it('has a Columns menu that adds a column per field, filled from the rows with no read per ticket', async () => {
      open({ fields, list: withValues })
      await screen.findByRole('table')
      await fireEvent.click(screen.getByRole('button', { name: 'Columns' }))
      const menu = await screen.findByRole('dialog', { name: 'Show custom fields as columns' })
      await fireEvent.click(within(menu).getByRole('checkbox', { name: 'Estimate' }))
      await fireEvent.click(within(menu).getByRole('checkbox', { name: 'Environment' }))
      expect(screen.getByRole('columnheader', { name: 'Estimate' })).toBeTruthy()
      const row2 = screen.getByRole('link', { name: 'Ticket 2' }).closest('tr')
      expect(row2.textContent).toContain('3.5')
      expect(row2.textContent).toContain('prod')
      const row1 = screen.getByRole('link', { name: 'Ticket 1' }).closest('tr')
      expect(row1.textContent).toContain('8')
      expect(row1.querySelector('[aria-label="Not set"]')).toBeTruthy()
      await fireEvent.click(within(menu).getByRole('checkbox', { name: 'Estimate' }))
      expect(screen.queryByRole('columnheader', { name: 'Estimate' })).toBeNull()
      expect(detailCalls()).toEqual([])
      expect(listCalls()).toHaveLength(1)
    })

    it('filters by a select field: the address and the request carry field:<id>', async () => {
      open({ fields })
      await screen.findByRole('table')
      expect(screen.queryByLabelText('Estimate')).toBeNull()
      await fireEvent.change(screen.getByLabelText('Environment'), { target: { value: 'prod' } })
      await waitFor(() => expect(listCalls().at(-1)).toBe('/api/spaces/eng/tickets?category=open&field%3A11=prod'))
      expect(location.search).toBe('?field%3A11=prod')
      await screen.findByRole('button', { name: 'Clear filters' })
      expect(screen.getByLabelText('Environment').value).toBe('prod')
    })

    it('reads a field filter from the address', async () => {
      open({ fields, search: '?field%3A11=dev' })
      await screen.findByRole('table')
      expect(listCalls()[0]).toBe('/api/spaces/eng/tickets?category=open&field%3A11=dev')
      await waitFor(() => expect(screen.getByLabelText('Environment').value).toBe('dev'))
      await fireEvent.click(screen.getByRole('button', { name: 'Clear filters' }))
      await waitFor(() => expect(listCalls().at(-1)).toBe('/api/spaces/eng/tickets?category=open'))
    })

    it('shows no Columns menu or field filter when the space has no custom fields, and a viewer gets them', async () => {
      const a = open()
      await screen.findByRole('table')
      expect(screen.queryByRole('button', { name: 'Columns' })).toBeNull()
      a.unmount()
      document.body.innerHTML = ''
      open({ role: 'viewer', fields })
      await screen.findByRole('table')
      expect(screen.getByRole('button', { name: 'Columns' })).toBeTruthy()
      expect(screen.getByLabelText('Environment')).toBeTruthy()
    })
  })

  describe('epic filter', () => {
    const epics = [
      ticket(5, { type: 'epic', title: 'Login rework' }),
      ticket(9, { type: 'epic', title: 'Billing overhaul' }),
    ]
    const list = (url) => json(200, { tickets: url.includes('type=epic') ? epics : [ticket(2), ticket(1)], next_cursor: null })

    it('offers Any epic, No epic and each epic, and puts the choice in the address and the request', async () => {
      open({ list })
      await screen.findByRole('table')
      await screen.findByRole('option', { name: 'ENG-5 Login rework' })
      expect(within(screen.getByLabelText('Epic')).getAllByRole('option').map((o) => o.textContent)).toEqual(['Any epic', 'No epic', 'ENG-5 Login rework', 'ENG-9 Billing overhaul'])
      await fireEvent.change(screen.getByLabelText('Epic'), { target: { value: 'ENG-5' } })
      await waitFor(() => expect(listCalls().at(-1)).toBe('/api/spaces/eng/tickets?category=open&epic=ENG-5'))
      expect(location.search).toBe('?epic=ENG-5')
      await fireEvent.change(screen.getByLabelText('Epic'), { target: { value: 'none' } })
      await waitFor(() => expect(listCalls().at(-1)).toBe('/api/spaces/eng/tickets?category=open&epic=none'))
      await fireEvent.click(screen.getByRole('button', { name: 'Clear filters' }))
      await waitFor(() => expect(listCalls().at(-1)).toBe('/api/spaces/eng/tickets?category=open'))
      expect(location.search).toBe('')
      expect(screen.getByLabelText('Epic').value).toBe('')
    })

    it('reads the epic from the address', async () => {
      open({ list, search: '?epic=ENG-9' })
      await screen.findByRole('table')
      expect(listCalls()[0]).toBe('/api/spaces/eng/tickets?category=open&epic=ENG-9')
      await waitFor(() => expect(screen.getByLabelText('Epic').value).toBe('ENG-9'))
    })
  })
})
