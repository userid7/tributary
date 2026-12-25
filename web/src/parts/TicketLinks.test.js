import { describe, it, expect, vi, beforeEach } from 'vitest'
import { render, screen, fireEvent, waitFor, within } from '@testing-library/svelte'
import TicketLinks from './TicketLinks.svelte'
import BlockedMark from './BlockedMark.svelte'
import TicketCard from './TicketCard.svelte'
import TicketTable from './TicketTable.svelte'

const json = (status, body) => new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })
const todo = { id: 1, name: 'To do', category: 'todo' }
const done = { id: 4, name: 'Done', category: 'done' }
const other = (n, title, status = todo, type = 'task') => ({ id: 700 + n, key: `ENG-${n}`, title, type, status })
const link = (kind, direction, ticket) => ({ kind, direction, phrase: kind, ticket })
const ticket = { key: 'ENG-7', number: 7 }
const links = [
  link('blocks', 'in', other(3, 'Rotate the key')),
  link('blocks', 'out', other(12, 'Ship it')),
  link('relates', 'out', other(15, 'Login fails', done, 'bug')),
  link('relates', 'in', other(16, 'Login also fails', todo, 'bug')),
]

let calls
function stub(handler) {
  calls = []
  globalThis.fetch = vi.fn(async (url, init) => {
    calls.push({ url, method: init?.method ?? 'GET', body: init?.body })
    return handler(url, init)
  })
}

describe('TicketLinks', () => {
  beforeEach(() => {
    document.body.innerHTML = ''
  })

  it('groups the links by what they say, a row each with type, key, title and status', () => {
    render(TicketLinks, { links, spaceKey: 'eng', ticket })
    expect(screen.getByRole('heading', { name: 'Links' })).toBeTruthy()
    const blockedBy = screen.getByRole('list', { name: 'Tickets this ticket is blocked by' })
    expect(within(blockedBy).getByRole('link', { name: 'Rotate the key' }).getAttribute('href')).toBe('/s/eng/t/3')
    expect(within(blockedBy).getByText('To do')).toBeTruthy()
    expect(within(screen.getByRole('list', { name: 'Tickets this ticket blocks' })).getByText('Ship it')).toBeTruthy()
    // "relates to" is one group whichever side made the link; the done ticket's key carries the check
    const relates = screen.getByRole('list', { name: 'Tickets this ticket relates to' })
    expect(within(relates).getAllByRole('listitem')).toHaveLength(2)
    expect(within(relates).getByRole('img', { name: 'done' })).toBeTruthy()
    expect(screen.queryByRole('list', { name: /duplicat/ })).toBeNull()
  })

  it('says there are no links, and viewers get no buttons', () => {
    const view = render(TicketLinks, { links: [], spaceKey: 'eng', ticket })
    expect(screen.getByText('None yet.')).toBeTruthy()
    expect(screen.queryByRole('button')).toBeNull()
    view.unmount()
    render(TicketLinks, { links, spaceKey: 'eng', ticket })
    expect(screen.queryByRole('button', { name: /Remove/ })).toBeNull()
    expect(screen.queryByRole('button', { name: 'Link ticket' })).toBeNull()
  })

  it('Remove names the ticket, asks the server for that link and reports the new list', async () => {
    stub(() => json(200, { links: [links[1]] }))
    const onchange = vi.fn()
    render(TicketLinks, { links, spaceKey: 'eng', ticket, canEdit: true, onchange })
    await fireEvent.click(screen.getByRole('button', { name: 'Remove link to ENG-3' }))
    await waitFor(() => expect(onchange).toHaveBeenCalledWith([links[1]]))
    expect(calls[0]).toMatchObject({ method: 'DELETE', url: '/api/spaces/eng/tickets/7/links?kind=blocks&from=ENG-3' })
    // a link this ticket made names the other end as `to`
    await fireEvent.click(screen.getByRole('button', { name: 'Remove link to ENG-12' }))
    await waitFor(() => expect(calls[1].url).toBe('/api/spaces/eng/tickets/7/links?kind=blocks&to=ENG-12'))
  })

  it('after Remove the next Remove has the focus, and the heading when none is left', async () => {
    let left = [links[0], links[1]]
    stub(() => {
      left = left.slice(1)
      return json(200, { links: left })
    })
    const view = render(TicketLinks, { links: left, spaceKey: 'eng', ticket, canEdit: true, onchange: (next) => view.rerender({ links: next }) })
    const press = async () => {
      const first = view.container.querySelector('li.row button')
      first.focus()
      await fireEvent.click(first)
    }
    await press()
    await waitFor(() => expect(view.container.querySelectorAll('li.row button')).toHaveLength(1))
    await waitFor(() => expect(document.activeElement).toBe(view.container.querySelector('li.row button')))
    await press()
    await waitFor(() => expect(document.activeElement).toBe(screen.getByRole('heading', { name: 'Links' })))
  })

  it('a refused Remove shows the reason and keeps the row', async () => {
    stub(() => json(400, { code: 'bad_request', message: 'There is no link "ENG-7 blocks ENG-12". Read the ticket to see its links.' }))
    render(TicketLinks, { links, spaceKey: 'eng', ticket, canEdit: true })
    await fireEvent.click(screen.getByRole('button', { name: 'Remove link to ENG-12' }))
    expect((await screen.findByRole('alert')).textContent).toContain('There is no link')
    expect(screen.getByRole('link', { name: 'Ship it' })).toBeTruthy()
  })

  it('Link ticket finds a ticket by key or title and links it in the chosen direction', async () => {
    stub((url) => {
      if (url.startsWith('/api/search?')) {
        return json(200, {
          results: [
            { id: 1, title: 'Fix login', ticket: { key: 'ENG-9', type: 'bug' } },
            { id: 2, title: 'Self', ticket: { key: 'ENG-7', type: 'task' } },
            { id: 3, title: 'A page', ticket: null },
          ],
        })
      }
      return json(201, { links: [link('blocks', 'in', other(9, 'Fix login'))] })
    })
    const onchange = vi.fn()
    render(TicketLinks, { links: [], spaceKey: 'eng', ticket, canEdit: true, onchange })
    await fireEvent.click(screen.getByRole('button', { name: 'Link ticket' }))
    expect(document.activeElement).toBe(screen.getByLabelText('Find a ticket'))
    await fireEvent.change(screen.getByLabelText('This ticket'), { target: { value: 'blocks:in' } })
    await fireEvent.input(screen.getByLabelText('Find a ticket'), { target: { value: 'login' } })
    const results = await screen.findByRole('list', { name: 'Tickets found' })
    // the ticket itself and pages are not offered
    expect(within(results).getAllByRole('listitem')).toHaveLength(1)
    expect(calls[0].url).toBe('/api/search?q=login&space=eng&limit=50')
    await fireEvent.click(within(results).getByRole('button', { name: /ENG-9/ }))
    await waitFor(() => expect(onchange).toHaveBeenCalled())
    expect(calls[1]).toMatchObject({ method: 'POST', url: '/api/spaces/eng/tickets/7/links' })
    expect(JSON.parse(calls[1].body)).toEqual({ kind: 'blocks', from: 'ENG-9' })
    await waitFor(() => expect(screen.queryByRole('group', { name: 'Link a ticket' })).toBeNull())
    expect(document.activeElement.textContent).toBe('Link ticket')
  })

  it('Enter picks the first match, a refusal is shown and Escape closes the picker', async () => {
    stub((url) => {
      if (url.startsWith('/api/search?')) return json(200, { results: [{ id: 1, title: 'Fix login', ticket: { key: 'ENG-9', type: 'bug' } }] })
      return json(400, { code: 'bad_request', message: 'ENG-7 already blocks ENG-9. Nothing changed.' })
    })
    render(TicketLinks, { links: [], spaceKey: 'eng', ticket, canEdit: true })
    await fireEvent.click(screen.getByRole('button', { name: 'Link ticket' }))
    const field = screen.getByLabelText('Find a ticket')
    await fireEvent.input(field, { target: { value: 'ENG-9' } })
    await screen.findByRole('list', { name: 'Tickets found' })
    await fireEvent.keyDown(field, { key: 'Enter' })
    expect((await screen.findByRole('alert')).textContent).toBe('ENG-7 already blocks ENG-9. Nothing changed.')
    expect(JSON.parse(calls[1].body)).toEqual({ kind: 'blocks', to: 'ENG-9' })
    await fireEvent.keyDown(field, { key: 'Escape' })
    await waitFor(() => expect(screen.queryByLabelText('Find a ticket')).toBeNull())
  })

  it('says when nothing matches', async () => {
    stub(() => json(200, { results: [] }))
    render(TicketLinks, { links: [], spaceKey: 'eng', ticket, canEdit: true })
    await fireEvent.click(screen.getByRole('button', { name: 'Link ticket' }))
    await fireEvent.input(screen.getByLabelText('Find a ticket'), { target: { value: 'zzz' } })
    expect((await screen.findByText(/No ticket matches "zzz"/)).textContent).toContain('Check the key')
  })
})

describe('the Blocked marker', () => {
  it('is one image named by the blockers, with the word beside the glyph', () => {
    render(BlockedMark, { keys: ['ENG-3', 'ENG-9'] })
    const mark = screen.getByRole('img', { name: 'Blocked by ENG-3, ENG-9' })
    expect(mark.textContent.trim()).toBe('Blocked')
  })

  const card = { id: 7, key: 'ENG-7', number: 7, space_key: 'eng', title: 'Deploy', type: 'task', status: todo, assignee: null, priority: 'medium', labels: [], points: null }

  it('shows on a board card only when open tickets block it', () => {
    const view = render(TicketCard, { ticket: { ...card, blocked_by: ['ENG-3'] }, statuses: [todo] })
    expect(screen.getByRole('img', { name: 'Blocked by ENG-3' })).toBeTruthy()
    view.unmount()
    render(TicketCard, { ticket: { ...card, blocked_by: [] }, statuses: [todo] })
    expect(screen.queryByRole('img', { name: /Blocked/ })).toBeNull()
  })

  it('shows in the table and in the phone rows', () => {
    const rows = [
      { ...card, updated_at: 1, fields: [], blocked_by: ['ENG-3', 'ENG-9'] },
      { ...card, id: 8, key: 'ENG-8', number: 8, title: 'Free', updated_at: 1, fields: [] },
    ]
    for (const compact of [false, true]) {
      const view = render(TicketTable, { rows, compact })
      expect(screen.getAllByRole('img', { name: 'Blocked by ENG-3, ENG-9' })).toHaveLength(1)
      view.unmount()
    }
  })
})
