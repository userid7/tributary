import { describe, it, expect, vi } from 'vitest'
import { render, screen, fireEvent, within } from '@testing-library/svelte'
import TicketCard from './TicketCard.svelte'
import BoardColumn from './BoardColumn.svelte'
import TicketsNav from './TicketsNav.svelte'

const statuses = [
  { id: 1, name: 'To do', category: 'todo' },
  { id: 2, name: 'In progress', category: 'in_progress' },
  { id: 4, name: 'Done', category: 'done' },
]
const ticket = (n, over = {}) => ({
  id: n, key: `ENG-${n}`, number: n, space_key: 'eng', title: `Ticket ${n}`, type: 'task', status: statuses[0],
  assignee: null, priority: 'medium', labels: [], points: null, ...over,
})

describe('TicketCard', () => {
  it('is one link with type, key, priority, points and the assignee', () => {
    render(TicketCard, { ticket: ticket(7, { type: 'bug', priority: 'high', points: 3, assignee: { username: 'rina', display_name: 'Rina Putri' }, labels: ['a', 'b', 'c', 'd', 'e'] }), statuses })
    expect(screen.getByRole('link', { name: 'Ticket 7' }).getAttribute('href')).toBe('/s/eng/t/7')
    expect(screen.getByRole('img', { name: 'Bug' })).toBeTruthy()
    expect(screen.getByText('ENG-7')).toBeTruthy()
    expect(screen.getByRole('img', { name: 'High priority' })).toBeTruthy()
    expect(screen.getByText('High')).toBeTruthy() // the word sits next to the glyph
    expect(screen.getByRole('img', { name: '3 points' }).textContent).toBe('3')
    expect(screen.getByRole('img', { name: 'Rina Putri' }).textContent.trim()).toBe('RP')
    expect(screen.getAllByRole('listitem').map((l) => l.textContent)).toEqual(['a', 'b', 'c', '+2'])
  })

  it('shows no points chip, no Medium priority and an empty slot for nobody', () => {
    render(TicketCard, { ticket: ticket(8), statuses })
    expect(screen.queryByRole('img', { name: /points/ })).toBeNull()
    expect(screen.getByRole('img', { name: 'Unassigned' }).textContent).toBe('')
    expect(screen.queryByText('Medium')).toBeNull()
  })

  it('has no Move menu when read-only', () => {
    render(TicketCard, { ticket: ticket(9), statuses })
    expect(screen.queryByRole('button', { name: 'Move' })).toBeNull()
  })

  it('puts Move in the meta row under the title, so it cannot overlap the title (review M6)', () => {
    const { container } = render(TicketCard, { ticket: ticket(10), statuses, canMove: true })
    const move = screen.getByRole('group', { name: /Move/ })
    expect(move.parentElement.classList.contains('meta')).toBe(true)
    expect(container.querySelector('.title').contains(move)).toBe(false)
  })

  it('the Move menu offers the other statuses, up and down, and reports the choice', async () => {
    const onmove = vi.fn()
    render(TicketCard, { ticket: ticket(10, { status: statuses[1] }), statuses, canMove: true, first: true, onmove })
    await fireEvent.click(screen.getByRole('button', { name: 'Move' }))
    const items = screen.getAllByRole('menuitem').map((i) => i.textContent.trim())
    expect(items).toEqual(['Move to To do', 'Move to Done', 'Move up', 'Move down'])
    expect(screen.getByRole('menuitem', { name: 'Move up' }).disabled).toBe(true)
    await fireEvent.click(screen.getByRole('menuitem', { name: 'Move to Done' }))
    expect(onmove).toHaveBeenCalledWith('status', 4)
    await fireEvent.click(screen.getByRole('button', { name: 'Move' }))
    await fireEvent.click(screen.getByRole('menuitem', { name: 'Move down' }))
    expect(onmove).toHaveBeenLastCalledWith('down')
  })
})

describe('BoardColumn', () => {
  it('counts the cards, adds up the points and lists them in order', () => {
    render(BoardColumn, { status: statuses[1], statuses, tickets: [ticket(1, { points: 2 }), ticket(2, { points: 1.5 }), ticket(3)] })
    const region = screen.getByRole('region', { name: 'In progress' })
    expect(within(region).getByRole('heading', { name: 'In progress' })).toBeTruthy()
    expect(within(region).getByLabelText('3 tickets').textContent).toBe('3')
    expect(within(region).getByText('3.5 pts')).toBeTruthy()
    expect(within(region).getAllByRole('link').map((a) => a.textContent)).toEqual(['Ticket 1', 'Ticket 2', 'Ticket 3'])
  })

  it('an empty column says so, and hides the points when no card has any', () => {
    render(BoardColumn, { status: statuses[0], statuses, tickets: [] })
    expect(screen.getByText('No tickets')).toBeTruthy()
    expect(screen.queryByText(/pts/)).toBeNull()
  })

  it('draws the drop line before the card at the index, not counting the dragged card', () => {
    const tickets = [ticket(1), ticket(2), ticket(3)]
    const line = (dropIndex, draggingKey = null) => {
      const { container, unmount } = render(BoardColumn, { status: statuses[0], statuses, tickets, dropIndex, draggingKey })
      const kids = [...container.querySelectorAll('ul > li')].map((li) => (li.classList.contains('line') ? '|' : li.textContent.trim().slice(0, 8)))
      unmount()
      return kids
    }
    expect(line(null)).toEqual(['Ticket 1', 'Ticket 2', 'Ticket 3'])
    expect(line(0).slice(0, 2)).toEqual(['|', 'Ticket 1'])
    expect(line(2).map((k) => k)).toEqual(['Ticket 1', 'Ticket 2', '|', 'Ticket 3'])
    expect(line(3).at(-1)).toBe('|')
    // dragging Ticket 1: index 1 is before Ticket 3 (Ticket 2 is the first card that counts, then Ticket 3)
    expect(line(1, 'ENG-1')).toEqual(['Ticket 1', 'Ticket 2', '|', 'Ticket 3'])
    expect(line(2, 'ENG-1').at(-1)).toBe('|')
  })

  it('an empty column marks itself as the target', () => {
    const { container } = render(BoardColumn, { status: statuses[0], statuses, tickets: [], dropIndex: 0 })
    expect(container.querySelector('.empty').getAttribute('data-over')).toBe('true')
  })
})

describe('TicketsNav', () => {
  it('links List, Board, Backlog, Epics and Reports and marks the current one', () => {
    render(TicketsNav, { spaceKey: 'eng', current: 'backlog' })
    const links = screen.getAllByRole('link')
    expect(links.map((a) => [a.textContent.trim(), a.getAttribute('href')])).toEqual([
      ['List', '/s/eng/tickets'], ['Board', '/s/eng/tickets/board'], ['Backlog', '/s/eng/tickets/backlog'], ['Epics', '/s/eng/tickets/epics'], ['Reports', '/s/eng/tickets/reports'],
    ])
    expect(screen.getByRole('link', { name: 'Backlog' }).getAttribute('aria-current')).toBe('page')
  })
})
