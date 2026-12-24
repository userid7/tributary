import { describe, it, expect, vi, afterEach } from 'vitest'
import { render, screen, fireEvent, waitFor } from '@testing-library/svelte'
import TicketFilters from './TicketFilters.svelte'
import BoardFilters from './BoardFilters.svelte'
import { countActive } from './FilterSheet.svelte'
import { narrow } from '../app/viewport.svelte.js'

afterEach(() => {
  narrow.on = false
})

const props = (over = {}) => ({ spaceKey: 'eng', epics: [], filters: { category: 'open' }, statuses: [], onchange: vi.fn(), ...over })

describe('countActive', () => {
  it('counts what narrows the list, not the default open category or the sort', () => {
    expect(countActive({ category: 'open', sort: 'key', order: 'asc' })).toBe(0)
    expect(countActive({ category: 'done', assignee: 'me', type: undefined, label: 'ui' })).toBe(3)
  })
})

describe('Filters on a narrow screen', () => {
  it('keeps the full row on a wide screen', () => {
    render(TicketFilters, props())
    expect(screen.getByLabelText('Status')).toBeTruthy()
    expect(screen.queryByRole('button', { name: /^Filters/ })).toBeNull()
  })

  it('folds into one Filters button that says how many are on', () => {
    narrow.on = true
    render(TicketFilters, props({ filters: { category: 'done', assignee: 'me' }, onclear: vi.fn() }))
    expect(screen.getByRole('button', { name: 'Filters, 2 on' })).toBeTruthy()
    expect(screen.queryByLabelText('Status')).toBeNull()
  })

  it('names the button plainly when nothing is on', () => {
    narrow.on = true
    render(BoardFilters, { spaceKey: 'eng', epics: [], filters: {}, onchange: vi.fn() })
    expect(screen.getByRole('button', { name: 'Filters' })).toBeTruthy()
  })

  it('opens the same controls in a sheet, Clear all resets, Done closes and focus returns to the button', async () => {
    narrow.on = true
    const onclear = vi.fn()
    const onchange = vi.fn()
    render(TicketFilters, props({ filters: { category: 'done' }, onclear, onchange }))
    const button = screen.getByRole('button', { name: 'Filters, 1 on' })
    button.focus()
    await fireEvent.click(button)
    const sheet = await screen.findByRole('dialog', { name: 'Filters' })
    expect(sheet).toBeTruthy()
    const status = await screen.findByLabelText('Show')
    expect(status.value).toBe('done')
    await fireEvent.change(screen.getByLabelText('Type'), { target: { value: 'bug' } })
    expect(onchange).toHaveBeenCalledWith({ category: 'done', type: 'bug' })
    await fireEvent.click(screen.getByRole('button', { name: 'Clear all' }))
    expect(onclear).toHaveBeenCalledTimes(1)
    await fireEvent.click(screen.getByRole('button', { name: 'Done' }))
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())
    await waitFor(() => expect(document.activeElement).toBe(button))
  })

  it('disables Clear all when no filter is on', async () => {
    narrow.on = true
    render(BoardFilters, { spaceKey: 'eng', epics: [], filters: {}, onchange: vi.fn() })
    await fireEvent.click(screen.getByRole('button', { name: 'Filters' }))
    await screen.findByRole('dialog')
    expect(screen.getByRole('button', { name: 'Clear all' }).disabled).toBe(true)
  })
})
