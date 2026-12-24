import { describe, it, expect } from 'vitest'
import { render, screen } from '@testing-library/svelte'
import TicketRowsShowcase from './TicketRowsShowcase.svelte'

describe('TicketRowsShowcase', () => {
  it('shows the phone rows and the table with the priority word', () => {
    render(TicketRowsShowcase)
    expect(screen.getAllByRole('list', { name: 'Tickets' })).toHaveLength(1)
    expect(screen.getAllByRole('table', { name: 'Tickets' })).toHaveLength(1)
    expect(screen.getAllByText('Highest').length).toBe(2)
  })
})
