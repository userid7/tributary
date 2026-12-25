import { describe, it, expect, vi, beforeEach } from 'vitest'
import { render, screen, fireEvent, waitFor, within } from '@testing-library/svelte'
import TicketTable from './TicketTable.svelte'
import ToastHost from '../ui/ToastHost.svelte'
import { toasts, clearToasts } from '../ui/toast.svelte.js'
import { session } from '../app/session.svelte.js'
import { narrow } from '../app/viewport.svelte.js'
import { select } from '../app/selectMode.svelte.js'

const json = (status, body) => new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })
const statuses = [
  { id: 1, name: 'To do', category: 'todo' },
  { id: 2, name: 'In review', category: 'in_progress' },
]
const row = (n, over = {}) => ({
  id: 100 + n,
  key: `ENG-${n}`,
  number: n,
  space_key: 'eng',
  title: `Ticket ${n}`,
  type: 'task',
  status: statuses[0],
  assignee: null,
  priority: 'medium',
  rank: n * 1024,
  sprint: null,
  updated_at: 1,
  fields: [],
  ...over,
})

let calls
function stub(bulk = () => json(200, { ok: true, count: 2, numbers: [1, 2] })) {
  calls = []
  globalThis.fetch = vi.fn(async (url, init) => {
    calls.push({ url, method: init?.method ?? 'GET', body: init?.body && JSON.parse(init.body) })
    if (url === '/api/spaces/eng/ticket-statuses') return json(200, { statuses })
    if (url === '/api/spaces/eng/sprints') return json(200, { sprints: [{ id: 5, name: 'Sprint 5', state: 'active' }] })
    if (url.startsWith('/api/spaces/eng/people')) return json(200, { people: [{ username: 'carol', display_name: 'Carol', can_see: true }, { username: 'dave', display_name: 'Dave', can_see: false }] })
    if (url === '/api/spaces/eng/tickets/bulk') return bulk(init)
    return json(404, { code: 'not_found', message: 'x' })
  })
}
// The bar's own count; the hidden live region repeats it.
const barCount = (text) => within(screen.getByRole('group', { name: 'Change the selected tickets' })).getByText(text)
const bulkCalls = () => calls.filter((c) => c.url === '/api/spaces/eng/tickets/bulk')

function show(over = {}) {
  const onchanged = vi.fn()
  const rows = over.rows ?? [row(1), row(2, { status: statuses[1], priority: 'low' }), row(3)]
  render(TicketTable, { rows, sort: 'rank', fields: [], spaceKey: 'eng', canEdit: true, onchanged, ...over })
  return { onchanged }
}

describe('bulk edit in the ticket list', () => {
  beforeEach(() => {
    document.body.innerHTML = ''
    clearToasts()
    narrow.on = false
    session.user = { id: 2, username: 'bob', display_name: 'Bob' }
    stub()
  })

  it('gives viewers no checkboxes', () => {
    show({ canEdit: false })
    expect(screen.queryAllByRole('checkbox')).toHaveLength(0)
  })

  it('selects rows, selects all shown rows, and Escape clears the selection', async () => {
    show()
    expect(screen.queryByRole('group', { name: 'Change the selected tickets' })).toBeNull()
    await fireEvent.click(screen.getByRole('checkbox', { name: 'Select ENG-1' }))
    await screen.findByRole('group', { name: 'Change the selected tickets' })
    expect(barCount('1 selected')).toBeTruthy()
    await fireEvent.click(screen.getByRole('checkbox', { name: 'Select all tickets shown' }))
    expect(barCount('3 selected')).toBeTruthy()
    expect(screen.getByRole('checkbox', { name: 'Select ENG-3' }).checked).toBe(true)
    await fireEvent.keyDown(window, { key: 'Escape' })
    await waitFor(() => expect(screen.queryByText('3 selected')).toBeNull())
    expect(screen.getByRole('checkbox', { name: 'Select ENG-1' }).checked).toBe(false)
  })

  it('words the trash question for one ticket and for several', async () => {
    show()
    await fireEvent.click(screen.getByRole('checkbox', { name: 'Select all tickets shown' }))
    await fireEvent.click(await screen.findByRole('button', { name: 'Move to trash' }))
    expect(screen.getByText('Move 3 tickets to the trash? A space admin can restore them from the trash.')).toBeTruthy()
  })

  it('shows phone boxes only in select mode, and Done or Escape leaves it', async () => {
    narrow.on = true
    show()
    expect(screen.queryAllByRole('checkbox')).toHaveLength(0)
    expect(select.can).toBe(true)
    select.on = true
    await fireEvent.click(await screen.findByRole('checkbox', { name: 'Select ENG-2' }))
    await fireEvent.click(await screen.findByRole('button', { name: 'Done' }))
    await waitFor(() => expect(screen.queryAllByRole('checkbox')).toHaveLength(0))
    expect(screen.queryByRole('group', { name: 'Change the selected tickets' })).toBeNull()
    select.on = true
    await screen.findByRole('checkbox', { name: 'Select ENG-2' })
    await fireEvent.keyDown(window, { key: 'Escape' })
    await waitFor(() => expect(select.on).toBe(false))
  })

  it('selects rows on the phone list too', async () => {
    narrow.on = true
    show()
    select.on = true
    await screen.findByRole('checkbox', { name: 'Select ENG-2' })
    await fireEvent.click(screen.getByRole('checkbox', { name: 'Select ENG-2' }))
    await screen.findByRole('group', { name: 'Change the selected tickets' })
    expect(barCount('1 selected')).toBeTruthy()
  })

  it('moves the selected tickets to a status, confirms in a toast, and Undo sends the earlier values back', async () => {
    const { onchanged } = show()
    await fireEvent.click(screen.getByRole('checkbox', { name: 'Select ENG-1' }))
    await fireEvent.click(screen.getByRole('checkbox', { name: 'Select ENG-3' }))
    await fireEvent.click(await screen.findByRole('button', { name: 'Status' }))
    await fireEvent.click(await screen.findByRole('menuitem', { name: 'In review' }))
    await waitFor(() => expect(bulkCalls()).toHaveLength(1))
    expect(bulkCalls()[0]).toMatchObject({ method: 'POST', body: { numbers: [1, 3], set: { status_id: 2 } } })
    await waitFor(() => expect(toasts[0]?.message).toBe('Moved 2 tickets to In review'))
    await waitFor(() => expect(screen.queryByRole('group', { name: 'Change the selected tickets' })).toBeNull())
    expect(onchanged).toHaveBeenCalledTimes(1)

    await toasts[0].action.onclick()
    expect(bulkCalls()).toHaveLength(2)
    expect(bulkCalls()[1].body).toEqual({ numbers: [1, 3], set: { status_id: 1 }, ranks: { 1: 1024, 3: 3072 } })
    expect(onchanged).toHaveBeenCalledTimes(2)
  })

  it('puts the bar after the list, never before the first row, and says where the actions are', async () => {
    show()
    const live = screen.getByRole('status')
    expect(live.textContent).toBe('')
    await fireEvent.click(screen.getByRole('checkbox', { name: 'Select ENG-1' }))
    const bar = await screen.findByRole('group', { name: 'Change the selected tickets' })
    const table = screen.getByRole('table')
    expect(table.compareDocumentPosition(bar) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    expect(bar.parentElement.className).toContain('bulk-bar')
    await waitFor(() => expect(live.textContent).toBe('1 selected. The actions are at the bottom of the list.'))
    await fireEvent.click(screen.getByRole('checkbox', { name: 'Select ENG-2' }))
    await waitFor(() => expect(live.textContent).toBe('2 selected'))
  })

  it('puts the bar after the phone cards too', async () => {
    narrow.on = true
    show()
    select.on = true
    await screen.findByRole('checkbox', { name: 'Select ENG-2' })
    await fireEvent.click(screen.getByRole('checkbox', { name: 'Select ENG-2' }))
    const bar = await screen.findByRole('group', { name: 'Change the selected tickets' })
    expect(screen.getByRole('list').compareDocumentPosition(bar) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
  })

  it('moves focus to Undo after a bulk change, and Undo swaps the toast for "Changed back."', async () => {
    const { onchanged } = show()
    render(ToastHost)
    await fireEvent.click(screen.getByRole('checkbox', { name: 'Select ENG-1' }))
    await fireEvent.click(await screen.findByRole('button', { name: 'Status' }))
    await fireEvent.click(await screen.findByRole('menuitem', { name: 'In review' }))
    const undo = await screen.findByRole('button', { name: 'Undo' })
    await waitFor(() => expect(document.activeElement).toBe(undo))
    await fireEvent.click(undo)
    await screen.findByText('Changed back.')
    expect(screen.queryByRole('button', { name: 'Undo' })).toBeNull()
    expect(toasts[0].action).toBeUndefined()
    await waitFor(() => expect(document.activeElement).toBe(screen.getByRole('checkbox', { name: 'Select all tickets shown' })))
    expect(onchanged).toHaveBeenCalledTimes(2)
  })

  it('says "Not changed back." when Undo fails', async () => {
    show()
    render(ToastHost)
    await fireEvent.click(screen.getByRole('checkbox', { name: 'Select ENG-1' }))
    await fireEvent.click(await screen.findByRole('button', { name: 'Status' }))
    await fireEvent.click(await screen.findByRole('menuitem', { name: 'In review' }))
    stub(() => json(500, { code: 'internal', message: 'x' }))
    await fireEvent.click(await screen.findByRole('button', { name: 'Undo' }))
    await screen.findByText('Not changed back. Check your connection and try again.')
  })

  it('Escape in the Undo toast dismisses it and focuses select-all', async () => {
    show()
    render(ToastHost)
    await fireEvent.click(screen.getByRole('checkbox', { name: 'Select ENG-1' }))
    await fireEvent.click(await screen.findByRole('button', { name: 'Status' }))
    await fireEvent.click(await screen.findByRole('menuitem', { name: 'In review' }))
    const undo = await screen.findByRole('button', { name: 'Undo' })
    await waitFor(() => expect(document.activeElement).toBe(undo))
    await fireEvent.keyDown(undo, { key: 'Escape' })
    await waitFor(() => expect(screen.queryByRole('button', { name: 'Undo' })).toBeNull())
    expect(document.activeElement).toBe(screen.getByRole('checkbox', { name: 'Select all tickets shown' }))
  })

  it('assigns to me, to a person of the space, or to nobody', async () => {
    show()
    await fireEvent.click(screen.getByRole('checkbox', { name: 'Select ENG-1' }))
    await fireEvent.click(await screen.findByRole('button', { name: 'Assignee' }))
    expect(screen.queryByRole('menuitem', { name: 'Dave' })).toBeNull()
    await fireEvent.click(await screen.findByRole('menuitem', { name: 'Carol' }))
    await waitFor(() => expect(bulkCalls()[0].body).toEqual({ numbers: [1], set: { assignee: 'carol' } }))
    await waitFor(() => expect(toasts[0]?.message).toBe('Assigned 1 ticket to Carol'))
    await toasts[0].action.onclick()
    expect(bulkCalls()[1].body).toEqual({ numbers: [1], set: { assignee: null } })
  })

  it('sends one undo call per earlier value', async () => {
    show()
    await fireEvent.click(screen.getByRole('checkbox', { name: 'Select all tickets shown' }))
    await fireEvent.click(await screen.findByRole('button', { name: 'Priority' }))
    await fireEvent.click(await screen.findByRole('menuitem', { name: 'High' }))
    await waitFor(() => expect(toasts[0]?.message).toBe('Set the priority of 3 tickets to High'))
    await toasts[0].action.onclick()
    expect(bulkCalls().slice(1).map((c) => c.body)).toEqual([
      { numbers: [1, 3], set: { priority: 'medium' } },
      { numbers: [2], set: { priority: 'low' } },
    ])
  })

  it('shows the refusal under the bar and keeps the selection', async () => {
    stub(() => json(400, { code: 'bad_request', message: 'ENG-3: Already done. Nothing was changed.' }))
    const { onchanged } = show()
    await fireEvent.click(screen.getByRole('checkbox', { name: 'Select ENG-1' }))
    await fireEvent.click(await screen.findByRole('button', { name: 'Priority' }))
    await fireEvent.click(await screen.findByRole('menuitem', { name: 'High' }))
    expect((await screen.findByRole('alert')).textContent).toContain('ENG-3: Already done. Nothing was changed.')
    expect(barCount('1 selected')).toBeTruthy()
    expect(onchanged).not.toHaveBeenCalled()
    expect(toasts).toHaveLength(0)
  })

  it('asks before moving the selection to the trash', async () => {
    const { onchanged } = show()
    await fireEvent.click(screen.getByRole('checkbox', { name: 'Select ENG-2' }))
    await fireEvent.click(await screen.findByRole('button', { name: 'Move to trash' }))
    expect(bulkCalls()).toHaveLength(0)
    expect(screen.getByText('Move 1 ticket to the trash? A space admin can restore it from the trash.')).toBeTruthy()
    await fireEvent.click(screen.getAllByRole('button', { name: 'Move to trash' }).at(-1))
    await waitFor(() => expect(bulkCalls()).toHaveLength(1))
    expect(bulkCalls()[0].body).toEqual({ numbers: [2], trash: true })
    await waitFor(() => expect(toasts[0]?.message).toBe('Moved 1 ticket to the trash'))
    expect(toasts[0].action).toBeUndefined()
    expect(onchanged).toHaveBeenCalled()
    await waitFor(() => expect(document.activeElement).toBe(screen.getByRole('checkbox', { name: 'Select all tickets shown' })))
  })

  it('Escape inside the bar puts focus on select-all', async () => {
    show()
    await fireEvent.click(screen.getByRole('checkbox', { name: 'Select ENG-1' }))
    const button = await screen.findByRole('button', { name: 'Status' })
    button.focus()
    await fireEvent.keyDown(button, { key: 'Escape' })
    await waitFor(() => expect(document.activeElement).toBe(screen.getByRole('checkbox', { name: 'Select all tickets shown' })))
  })

  it('phone: Done in select mode puts focus on the Select button', async () => {
    narrow.on = true
    const select_ = document.body.appendChild(document.createElement('span'))
    select_.className = 'select-mode'
    select_.innerHTML = '<button>Select</button>'
    show()
    select.on = true
    await fireEvent.click(await screen.findByRole('checkbox', { name: 'Select ENG-2' }))
    const done = await screen.findByRole('button', { name: 'Done' })
    done.focus()
    await fireEvent.click(done)
    await waitFor(() => expect(document.activeElement).toBe(select_.firstChild))
  })
})
