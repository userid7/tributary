import { describe, it, expect } from 'vitest'
import { render, screen } from '@testing-library/svelte'
import TicketKey from './TicketKey.svelte'
import StatusLozenge from './StatusLozenge.svelte'
import PriorityIcon from './PriorityIcon.svelte'
import TicketTypeIcon from './TicketTypeIcon.svelte'

describe('TicketKey', () => {
  it('is plain text, a link, a link with the done check, or a muted missing key', () => {
    const a = render(TicketKey, { ticketKey: 'ENG-1' })
    expect(screen.getByText('ENG-1').tagName).toBe('SPAN')
    a.unmount()
    const b = render(TicketKey, { ticketKey: 'ENG-2', href: '/s/eng/t/2', resolved: true })
    expect(screen.getByRole('link').getAttribute('href')).toBe('/s/eng/t/2')
    expect(screen.getByRole('img', { name: 'done' })).toBeTruthy()
    b.unmount()
    render(TicketKey, { ticketKey: 'ENG-9', missing: true })
    expect(screen.queryByRole('link')).toBeNull()
    expect(screen.getByTitle("Not found, or you don't have access.")).toBeTruthy()
  })
})

describe('StatusLozenge', () => {
  it('shows the name and the category, and cuts long names but keeps them in title', () => {
    const a = render(StatusLozenge, { name: 'In progress', category: 'in_progress' })
    expect(screen.getByText('In progress').parentElement.getAttribute('data-category')).toBe('in_progress')
    a.unmount()
    render(StatusLozenge, { name: 'Waiting for the vendor', category: 'todo' })
    expect(screen.getByText('Waiting for the…')).toBeTruthy()
    expect(screen.getByTitle('Waiting for the vendor')).toBeTruthy()
  })
})

describe('PriorityIcon and TicketTypeIcon', () => {
  it('carry an accessible name, or hide when decorative', () => {
    const a = render(PriorityIcon, { priority: 'highest' })
    expect(screen.getByRole('img', { name: 'Highest priority' })).toBeTruthy()
    expect(screen.getByTitle('Highest priority')).toBeTruthy() // the tooltip, for sighted people
    a.unmount()
    const b = render(TicketTypeIcon, { type: 'subtask' })
    expect(screen.getByRole('img', { name: 'Sub-task' })).toBeTruthy()
    b.unmount()
    const c = render(TicketTypeIcon, { type: 'bug', decorative: true })
    expect(screen.queryByRole('img')).toBeNull()
    c.unmount()
  })

  it('with word writes the priority next to the glyph and is still announced once', () => {
    const { container } = render(PriorityIcon, { priority: 'medium', word: true })
    expect(screen.getAllByRole('img', { name: 'Medium priority' })).toHaveLength(1)
    expect(container.querySelector('svg').getAttribute('aria-hidden')).toBe('true')
    const word = screen.getByText('Medium')
    expect(word.getAttribute('aria-hidden')).toBe('true')
    expect(word.parentElement.getAttribute('aria-label')).toBe('Medium priority')
  })
})
