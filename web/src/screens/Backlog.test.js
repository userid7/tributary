import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest'
import { render, screen, fireEvent, waitFor, within } from '@testing-library/svelte'
import App from '../App.svelte'
import { route } from '../app/router.svelte.js'
import { localDay } from '../app/board.js'
import { session } from '../app/session.svelte.js'
import { toasts, clearToasts } from '../ui/toast.svelte.js'
import { narrow } from '../app/viewport.svelte.js'
import { layout, unlayout, at, down, move, up } from '../app/dnd.test.helper.js'

const json = (status, body) => new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })
const me = { id: 2, username: 'bob', display_name: 'Bob', is_site_admin: false }
const todo = { id: 1, name: 'To do', category: 'todo' }
const done = { id: 4, name: 'Done', category: 'done' }
const ticket = (n, sprint = null, over = {}) => ({
  id: 100 + n, key: `ENG-${n}`, number: n, space_key: 'eng', title: `Ticket ${n}`, type: 'task', status: todo,
  assignee: null, priority: 'medium', labels: [], points: null, sprint, rank: n, updated_at: 1, ...over,
})
const zero = { tickets: 0, done_tickets: 0, points: 0, done_points: 0 }
const s14 = { id: 7, name: 'Sprint 14', goal: '', starts_on: '2026-12-14', ends_on: '2026-12-25', state: 'active', closed_at: null, totals: zero }
const s15 = { id: 8, name: 'Sprint 15', goal: '', starts_on: null, ends_on: null, state: 'planned', closed_at: null, totals: zero }
const s16 = { id: 9, name: 'Sprint 16', goal: '', starts_on: '2027-01-04', ends_on: '2027-01-15', state: 'planned', closed_at: null, totals: zero }
// Sprint 14 holds ENG-1 (3 points) and the done ENG-2; the backlog holds ENG-3 and ENG-4; Sprint 15 is empty.
const open = () => [ticket(1, 7, { points: 3 }), ticket(3), ticket(4, null, { points: 2, labels: ['a', 'b', 'c'] })]
const sprintTickets = () => [ticket(1, 7, { points: 3 }), ticket(2, 7, { status: done, points: 1 })]

let calls

function setup({ role = 'editor', sprints = [s14, s15], tickets = open(), active = sprintTickets(), post, patch, list } = {}) {
  session.status = 'in'
  session.user = me
  calls = []
  let current = sprints
  globalThis.fetch = vi.fn(async (url, init) => {
    const method = init?.method ?? 'GET'
    calls.push({ url, method, body: init?.body ? JSON.parse(init.body) : undefined })
    if (url === '/api/me') return json(200, { user: me })
    if (url === '/api/spaces/eng') return json(200, { space: { key: 'eng', name: 'Engineering', role } })
    if (url === '/api/spaces/eng/tickets/settings') return json(200, { enabled: true, prefix: 'ENG' })
    if (url === '/api/spaces/eng/ticket-statuses') return json(200, { statuses: [todo, done] })
    if (url === '/api/spaces/eng/sprints' && method === 'GET') return json(200, { sprints: current })
    if (url.startsWith('/api/spaces/eng/tickets?')) {
      if (list) return list(url)
      return json(200, { tickets: url.includes('sprint=active') ? active : tickets, next_cursor: null })
    }
    const handler = method === 'POST' ? post : method === 'PATCH' ? patch : null
    const r = handler?.(url, init.body ? JSON.parse(init.body) : undefined, (next) => (current = next))
    return r ?? json(404, { code: 'not_found', message: 'x' })
  })
  history.replaceState(null, '', '/s/eng/tickets/backlog')
  route.path = '/s/eng/tickets/backlog'
  route.search = ''
  return render(App)
}

const box = (name) => screen.getByRole('region', { name: `${name}, tickets` })
const rowsIn = (name) => within(box(name)).queryAllByRole('link', { name: /^Ticket \d/ }).map((a) => a.textContent)
const sends = (method) => calls.filter((c) => c.method === method)
const dragRow = async (key, to) => {
  const from = { x: 10, y: 110 }
  await down(document.querySelector(`[data-item="${key}"]`), from)
  await move({ x: from.x + 20, y: from.y })
  await move(to)
  await up(to)
  await new Promise((r) => setTimeout(r, 5))
}

describe('Backlog', () => {
  beforeEach(() => {
    document.body.innerHTML = ''
    layout()
    clearToasts()
  })
  afterEach(unlayout)

  it('lists the running sprint, the planned sprints and the backlog with counts and points', async () => {
    setup()
    await screen.findByRole('region', { name: 'Backlog, tickets' })
    expect(rowsIn('Sprint 14')).toEqual(['Ticket 1', 'Ticket 2'])
    expect(within(box('Sprint 14')).getByText('2 tickets')).toBeTruthy()
    expect(within(box('Sprint 14')).getByText('4 pts')).toBeTruthy()
    expect(within(box('Sprint 14')).getByText('Dec 14 to Dec 25, 2026')).toBeTruthy()
    expect(within(box('Sprint 14')).getByRole('link', { name: 'Sprint 14' }).getAttribute('href')).toBe('/s/eng/tickets/sprints/7')
    expect(within(box('Sprint 15')).getByText('No dates yet')).toBeTruthy()
    expect(within(box('Sprint 15')).getByText('No tickets in this sprint. Drag tickets here from the backlog.')).toBeTruthy()
    expect(rowsIn('Backlog')).toEqual(['Ticket 3', 'Ticket 4'])
    expect(within(box('Backlog')).getByText('+1')).toBeTruthy()
    expect(calls.map((c) => c.url)).toContain('/api/spaces/eng/tickets?category=open&limit=200')
    expect(calls.map((c) => c.url)).toContain('/api/spaces/eng/tickets?sprint=active&limit=200')
  })

  it('leaves epics out: only work items are rows', async () => {
    setup({ tickets: [...open(), ticket(9, null, { type: 'epic', title: 'Epic nine' })] })
    await screen.findByRole('region', { name: 'Backlog, tickets' })
    expect(rowsIn('Backlog')).toEqual(['Ticket 3', 'Ticket 4'])
    expect(screen.queryByText('Epic nine')).toBeNull()
  })

  it('Start sprint is disabled while another runs, and says why', async () => {
    setup()
    await screen.findByRole('region', { name: 'Backlog, tickets' })
    const start = within(box('Sprint 15')).getByRole('button', { name: 'Start sprint' })
    expect(start.disabled).toBe(true)
    expect(within(box('Sprint 15')).getByText('Sprint 14 is running. Complete it before starting another.')).toBeTruthy()
    expect(within(box('Sprint 14')).getByRole('button', { name: 'Complete sprint' })).toBeTruthy()
  })

  it('dragging a row onto a sprint box changes its sprint at once, and onto the backlog clears it', async () => {
    let finish
    setup({ patch: () => new Promise((r) => (finish = () => r(json(200, { ticket: {} })))) })
    await screen.findByRole('region', { name: 'Backlog, tickets' })
    await dragRow('ENG-3', at(1, 0)) // the Sprint 15 box
    expect(sends('PATCH').at(-1)).toMatchObject({ url: '/api/spaces/eng/tickets/3', body: { sprint_id: 8 } })
    expect(rowsIn('Sprint 15')).toEqual(['Ticket 3'])
    expect(rowsIn('Backlog')).toEqual(['Ticket 4'])
    finish()
    await waitFor(() => expect(screen.getByText('ENG-3 moved to Sprint 15.')).toBeTruthy())
    finish = null
    const again = dragRow('ENG-1', at(2, 0)) // the backlog box
    await again
    expect(sends('PATCH').at(-1)).toMatchObject({ url: '/api/spaces/eng/tickets/1', body: { sprint_id: null } })
  })

  it('rolls a row back with the server reason when the move is refused', async () => {
    setup({ patch: () => json(422, { code: 'invalid', message: 'That sprint is closed.' }) })
    await screen.findByRole('region', { name: 'Backlog, tickets' })
    await dragRow('ENG-3', at(1, 0))
    expect((await screen.findByRole('alert')).textContent).toContain('Not moved. That sprint is closed.')
    expect(rowsIn('Backlog')).toEqual(['Ticket 3', 'Ticket 4'])
    expect(rowsIn('Sprint 15')).toEqual([])
  })

  it('under 800 px rows and sprint headers have "More actions" menus', async () => {
    narrow.on = true
    try {
      setup()
      await screen.findByRole('region', { name: 'Backlog, tickets' })
      expect(screen.getByRole('button', { name: 'More actions for ENG-1' })).toBeTruthy()
      expect(within(box('Backlog')).queryByText('+1')).toBeTruthy() // drawn, hidden by CSS under 800 px
      await fireEvent.click(screen.getByRole('button', { name: 'More actions for Sprint 14' }))
      expect(screen.getAllByRole('menuitem').map((i) => i.textContent.trim())).toEqual(['Edit', 'Complete sprint', 'Sprint report'])
    } finally {
      narrow.on = false
    }
  })

  it('the Move to menu lists the other sprints and the backlog', async () => {
    setup({ sprints: [s14, s15, s16], patch: () => json(200, { ticket: {} }) })
    await screen.findByRole('region', { name: 'Backlog, tickets' })
    const menu = (key) => within(screen.getByRole('group', { name: `Move ${key}` }))
    await fireEvent.click(menu('ENG-1').getByRole('button', { name: 'Move to' }))
    expect(screen.getAllByRole('menuitem').map((i) => i.textContent.trim())).toEqual(['Move to Sprint 16', 'Move to Sprint 15', 'Move to Backlog'])
    await fireEvent.click(screen.getByRole('menuitem', { name: 'Move to Backlog' }))
    await waitFor(() => expect(sends('PATCH').at(-1).body).toEqual({ sprint_id: null }))
    await waitFor(() => expect(rowsIn('Backlog')).toEqual(['Ticket 1', 'Ticket 3', 'Ticket 4']))
    await fireEvent.click(menu('ENG-3').getByRole('button', { name: 'Move to' }))
    expect(screen.getAllByRole('menuitem').map((i) => i.textContent.trim())).toEqual(['Move to Sprint 14', 'Move to Sprint 16', 'Move to Sprint 15'])
    await fireEvent.click(screen.getByRole('menuitem', { name: 'Move to Sprint 16' }))
    await waitFor(() => expect(sends('PATCH').at(-1)).toMatchObject({ url: '/api/spaces/eng/tickets/3', body: { sprint_id: 9 } }))
  })

  it('Create sprint posts the name, goal and dates, shows the server reason when refused, then lists the sprint', async () => {
    let refuse = true
    setup({
      post: (url, body, set) => {
        if (!url.endsWith('/sprints')) return undefined
        if (refuse) return json(422, { code: 'invalid', message: 'A sprint named Sprint 16 already exists.' })
        set([s14, s15, { ...s16, name: body.name, goal: body.goal }])
        return json(201, { sprint: s16 })
      },
    })
    await fireEvent.click(await screen.findByRole('button', { name: 'Create sprint' }))
    const dialog = await screen.findByRole('dialog', { name: 'Create sprint' })
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Create sprint' }))
    expect(await within(dialog).findByText('Give the sprint a name.')).toBeTruthy()
    await fireEvent.input(within(dialog).getByLabelText('Name'), { target: { value: 'Sprint 16' } })
    await fireEvent.input(within(dialog).getByLabelText('Goal'), { target: { value: 'Polish' } })
    await fireEvent.input(within(dialog).getByLabelText('Starts on'), { target: { value: '2027-01-04' } })
    await fireEvent.input(within(dialog).getByLabelText('Ends on'), { target: { value: '2027-01-01' } })
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Create sprint' }))
    expect(await within(dialog).findByText('The end date comes before the start date.')).toBeTruthy()
    await fireEvent.input(within(dialog).getByLabelText('Ends on'), { target: { value: '2027-01-15' } })
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Create sprint' }))
    expect(await within(dialog).findByText('A sprint named Sprint 16 already exists.')).toBeTruthy()
    expect(sends('POST').at(-1).body).toEqual({ name: 'Sprint 16', goal: 'Polish', starts_on: '2027-01-04', ends_on: '2027-01-15' })
    refuse = false
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Create sprint' }))
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())
    expect(await screen.findByRole('region', { name: 'Sprint 16, tickets' })).toBeTruthy()
  })

  it('Edit sprint patches only the sprint and saves the changed fields', async () => {
    setup({ patch: (url, body, set) => (url.endsWith('/sprints/8') ? (set([s14, { ...s15, ...body }]), json(200, { sprint: s15 })) : undefined) })
    await screen.findByRole('region', { name: 'Backlog, tickets' })
    await fireEvent.click(within(box('Sprint 15')).getByRole('button', { name: 'Edit' }))
    const dialog = await screen.findByRole('dialog', { name: 'Edit Sprint 15' })
    await fireEvent.input(within(dialog).getByLabelText('Name'), { target: { value: 'Sprint 15b' } })
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Save sprint' }))
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())
    expect(sends('PATCH').at(-1)).toMatchObject({ url: '/api/spaces/eng/sprints/8', body: { name: 'Sprint 15b' } })
    expect(await screen.findByRole('region', { name: 'Sprint 15b, tickets' })).toBeTruthy()
  })

  it('Start sprint needs both dates, patches them if changed, starts, and shows the server reason', async () => {
    let answer = json(422, { code: 'invalid', message: 'Sprint 14 is running. Complete it before starting another.' })
    setup({
      sprints: [s15, s16],
      active: [],
      post: (url, body, set) => (url.endsWith('/sprints/9/start') ? answer : url.endsWith('/sprints/8/start') ? (set([{ ...s15, state: 'active' }, s16]), json(200, { sprint: s15 })) : undefined),
      patch: (url, body, set) => (url.endsWith('/sprints/8') ? json(200, { sprint: { ...s15, ...body } }) : undefined),
    })
    await screen.findByRole('region', { name: 'Backlog, tickets' })
    await fireEvent.click(within(box('Sprint 15')).getByRole('button', { name: 'Start sprint' }))
    const dialog = await screen.findByRole('dialog', { name: 'Start Sprint 15?' })
    expect(within(dialog).getByLabelText('Starts on').value).toMatch(/^\d{4}-\d{2}-\d{2}$/) // prefilled: today and two weeks on
    await fireEvent.input(within(dialog).getByLabelText('Starts on'), { target: { value: '' } })
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Start Sprint 15' }))
    expect(await within(dialog).findByText('Pick a start and an end date.')).toBeTruthy()
    expect(sends('POST').length).toBe(0)
    await fireEvent.input(within(dialog).getByLabelText('Starts on'), { target: { value: '2027-01-04' } })
    await fireEvent.input(within(dialog).getByLabelText('Ends on'), { target: { value: '2027-01-15' } })
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Start Sprint 15' }))
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())
    expect(sends('PATCH').at(-1)).toMatchObject({ url: '/api/spaces/eng/sprints/8', body: { starts_on: '2027-01-04', ends_on: '2027-01-15' } })
    expect(sends('POST').at(-1).url).toBe('/api/spaces/eng/sprints/8/start')
    await waitFor(() => expect(within(box('Sprint 15')).getByRole('button', { name: 'Complete sprint' })).toBeTruthy())

    // a sprint that already has dates starts with no PATCH, and a refusal from the server stays in the dialog
    await fireEvent.click(within(box('Sprint 16')).getByRole('button', { name: 'Start sprint' }))
    // (Sprint 15 now runs, so the button is disabled; the server's reason is the one tested below with a stale page)
    expect(within(box('Sprint 16')).getByText('Sprint 15 is running. Complete it before starting another.')).toBeTruthy()
  })

  it('shows the server refusal when starting a sprint another tab already blocked', async () => {
    setup({
      sprints: [{ ...s16, starts_on: '2026-01-05', ends_on: '2026-01-16' }],
      active: [],
      post: (url) => (url.endsWith('/sprints/9/start') ? json(422, { code: 'invalid', message: 'Sprint 14 is running. Complete it before starting another.' }) : undefined),
    })
    await screen.findByRole('region', { name: 'Backlog, tickets' })
    await fireEvent.click(within(box('Sprint 16')).getByRole('button', { name: 'Start sprint' }))
    const dialog = await screen.findByRole('dialog', { name: 'Start Sprint 16?' })
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Start Sprint 16' }))
    expect(await within(dialog).findByText('Sprint 14 is running. Complete it before starting another.')).toBeTruthy()
    expect(sends('PATCH').length).toBe(0)
    expect(screen.getByRole('dialog')).toBeTruthy()
  })

  const at28 = { ...s16, starts_on: '2099-12-28', ends_on: '2099-12-31' }

  it('asks before starting a sprint ahead of its start date; Cancel and Escape go back to Start sprint', async () => {
    setup({ sprints: [at28], active: [] })
    await screen.findByRole('region', { name: 'Backlog, tickets' })
    const start = within(box('Sprint 16')).getByRole('button', { name: 'Start sprint' })
    for (const leave of [(strip) => fireEvent.click(within(strip).getByRole('button', { name: 'Cancel' })), (strip) => fireEvent.keyDown(strip, { key: 'Escape' })]) {
      start.focus()
      await fireEvent.click(start)
      const strip = screen.getByRole('group', { name: 'Sprint 16 is set to start on Dec 28. Start it today?' })
      expect(document.activeElement.textContent.trim()).toBe('Cancel')
      await leave(strip)
      await waitFor(() => expect(document.activeElement).toBe(start))
      expect(screen.queryByRole('group', { name: /Start it today/ })).toBeNull()
    }
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(sends('POST').length + sends('PATCH').length).toBe(0)
  })

  it('Start today moves the start date to today, starts, and focuses Complete sprint', async () => {
    setup({
      sprints: [at28],
      active: [],
      patch: () => json(200, { sprint: at28 }),
      post: (url, body, set) => (url.endsWith('/sprints/9/start') ? (set([{ ...at28, state: 'active' }]), json(200, { sprint: at28 })) : undefined),
    })
    await screen.findByRole('region', { name: 'Backlog, tickets' })
    await fireEvent.click(within(box('Sprint 16')).getByRole('button', { name: 'Start sprint' }))
    await fireEvent.click(screen.getByRole('button', { name: 'Start today' }))
    await waitFor(() => expect(document.activeElement.textContent.trim()).toBe('Complete sprint'))
    expect(sends('PATCH').at(-1).body).toEqual({ starts_on: localDay() })
    expect(sends('POST').at(-1).url).toBe('/api/spaces/eng/sprints/9/start')
  })

  it('asks nothing on the start date or after it', async () => {
    setup({ sprints: [{ ...s16, starts_on: localDay(), ends_on: '2099-12-31' }], active: [] })
    await screen.findByRole('region', { name: 'Backlog, tickets' })
    await fireEvent.click(within(box('Sprint 16')).getByRole('button', { name: 'Start sprint' }))
    expect(await screen.findByRole('dialog', { name: 'Start Sprint 16?' })).toBeTruthy()
    expect(screen.queryByRole('group', { name: /Start it today/ })).toBeNull()
  })

  it('Complete sprint from the backlog moves the unfinished tickets where chosen', async () => {
    setup({ post: (url, body, set) => (url.endsWith('/sprints/7/close') ? (set([s15, { ...s14, state: 'closed' }]), json(200, { sprint: s14 })) : undefined) })
    await screen.findByRole('region', { name: 'Backlog, tickets' })
    await fireEvent.click(within(box('Sprint 14')).getByRole('button', { name: 'Complete sprint' }))
    const dialog = await screen.findByRole('dialog', { name: 'Complete Sprint 14?' })
    expect(within(dialog).getByText('1 done, 1 not done')).toBeTruthy()
    await fireEvent.click(within(dialog).getByRole('radio', { name: 'Sprint 15' }))
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Complete Sprint 14' }))
    await waitFor(() => expect(sends('POST').at(-1)).toMatchObject({ url: '/api/spaces/eng/sprints/7/close', body: { move_to: '8' } }))
    await waitFor(() => expect(screen.queryByRole('region', { name: 'Sprint 14, tickets' })).toBeNull())
  })

  it('viewers read: no buttons, no menus, no drag', async () => {
    setup({ role: 'viewer', patch: () => json(200, {}) })
    await screen.findByRole('region', { name: 'Backlog, tickets' })
    for (const name of ['Create sprint', 'Create ticket', 'Start sprint', 'Complete sprint', 'Edit', 'Move to']) expect(screen.queryByRole('button', { name })).toBeNull()
    expect(within(box('Sprint 15')).getByText('No tickets in this sprint.')).toBeTruthy()
    await dragRow('ENG-3', at(1, 0))
    expect(sends('PATCH').length).toBe(0)
    expect(rowsIn('Backlog')).toEqual(['Ticket 3', 'Ticket 4'])
  })

  it('an empty backlog explains itself, and a failed load offers Try again', async () => {
    setup({ tickets: [] })
    expect(await screen.findByText('The backlog is empty. Open tickets without a sprint show up here.')).toBeTruthy()
    document.body.innerHTML = ''
    let n = 0
    setup({ list: () => (n++ < 2 ? json(500, { code: 'x', message: 'boom' }) : json(200, { tickets: open(), next_cursor: null })) })
    expect(await screen.findByText("Couldn't load the backlog.")).toBeTruthy()
    await fireEvent.click(screen.getByRole('button', { name: 'Try again' }))
    expect(await screen.findByRole('region', { name: 'Backlog, tickets' })).toBeTruthy()
  })

  it('Start sprint says so, and focus goes to the started sprint', async () => {
    setup({
      sprints: [{ ...s15, starts_on: '2020-01-06', ends_on: '2020-01-17' }],
      tickets: [],
      patch: () => json(200, {}),
      post: (url, body, set) => (url.endsWith('/sprints/8/start') ? (set([{ ...s15, state: 'active' }]), json(200, {})) : null),
    })
    await screen.findByRole('region', { name: 'Backlog, tickets' })
    await fireEvent.click(within(box('Sprint 15')).getByRole('button', { name: 'Start sprint' }))
    await fireEvent.click(within(await screen.findByRole('dialog')).getByRole('button', { name: 'Start Sprint 15' }))
    await waitFor(() => expect(toasts[0]?.message).toBe('Started Sprint 15.'))
    await waitFor(() => expect(document.activeElement).toBe(within(box('Sprint 15')).getByRole('button', { name: 'Complete sprint' })))
  })

  it('Complete sprint says how many tickets moved, and focus goes to the first box heading', async () => {
    setup({ post: (url, body, set) => (url.endsWith('/sprints/7/close') ? (set([s15]), json(200, {})) : null) })
    await screen.findByRole('region', { name: 'Backlog, tickets' })
    await fireEvent.click(within(box('Sprint 14')).getByRole('button', { name: 'Complete sprint' }))
    await fireEvent.click(within(await screen.findByRole('dialog')).getByRole('button', { name: 'Complete Sprint 14' }))
    await waitFor(() => expect(toasts[0]?.message).toBe('Completed Sprint 14. 1 open ticket moved to Backlog.'))
    await waitFor(() => expect(document.activeElement).toBe(within(box('Sprint 15')).getByRole('heading', { name: 'Sprint 15' })))
  })

  it('a menu move leaves focus on the next row menu, then on the backlog heading', async () => {
    setup({ patch: () => json(200, {}) })
    await screen.findByRole('region', { name: 'Backlog, tickets' })
    const menu = (key) => document.querySelector(`[data-item="${key}"] .move [aria-controls]`)
    const moveOn = async (key) => {
      await fireEvent.click(menu(key))
      await fireEvent.click(screen.getByRole('menuitem', { name: 'Move to Sprint 15' }))
    }
    await moveOn('ENG-3')
    await waitFor(() => expect(document.activeElement).toBe(menu('ENG-4')))
    await moveOn('ENG-4')
    await waitFor(() => expect(document.activeElement).toBe(within(box('Backlog')).getByRole('heading', { name: 'Backlog' })))
  })

  it('a refused menu move puts focus back on the row menu', async () => {
    setup({ patch: () => json(422, { code: 'invalid', message: 'No.' }) })
    await screen.findByRole('region', { name: 'Backlog, tickets' })
    await fireEvent.click(document.querySelector('[data-item="ENG-3"] .move [aria-controls]'))
    await fireEvent.click(screen.getByRole('menuitem', { name: 'Move to Sprint 15' }))
    await screen.findByRole('alert')
    await waitFor(() => expect(document.activeElement).toBe(document.querySelector('[data-item="ENG-3"] .move [aria-controls]')))
  })

  it('on touch an empty sprint does not say to drag', async () => {
    window.matchMedia = vi.fn(() => ({ matches: true }))
    try {
      setup()
      await screen.findByRole('region', { name: 'Backlog, tickets' })
      expect(within(box('Sprint 15')).getByText("No tickets in this sprint. Move tickets here with a ticket's menu in the backlog.")).toBeTruthy()
    } finally {
      delete window.matchMedia
    }
  })

  it('names the backlog when its first load fails', async () => {
    setup()
    const real = globalThis.fetch
    globalThis.fetch = vi.fn((url, init) => (url === '/api/spaces/eng' ? Promise.resolve(json(500, {})) : real(url, init)))
    expect(await screen.findByText("Couldn't load the backlog.")).toBeTruthy()
    expect(screen.getByRole('button', { name: 'Try again' })).toBeTruthy()
  })
})
