import { describe, it, expect, vi } from 'vitest'
import { render, screen, fireEvent, within } from '@testing-library/svelte'
import Suggestions from './Suggestions.svelte'

const options = [
  { id: 'a', label: 'Rina Putri', detail: '@rina' },
  { id: 'b', label: 'Ayu Pratiwi', detail: '@ayu', note: 'No role here.', group: "Can't see Engineering" },
]

describe('Suggestions', () => {
  it('is a listbox with ids a field can point at, the active row selected, and a label per group', () => {
    render(Suggestions, { props: { id: 'pk', label: 'People', options, active: 1 } })
    const list = screen.getByRole('listbox', { name: 'People' })
    const rows = within(list).getAllByRole('option')
    expect(rows.map((r) => r.id)).toEqual(['pk-0', 'pk-1'])
    expect(rows.map((r) => r.getAttribute('aria-selected'))).toEqual(['false', 'true'])
    expect(within(list).getByText("Can't see Engineering")).toBeTruthy()
    expect(within(list).getByText('No role here.')).toBeTruthy()
  })

  it('picks on a click without taking focus from the field', async () => {
    const onpick = vi.fn()
    render(Suggestions, { props: { id: 'pk', label: 'People', options, onpick } })
    const row = screen.getByRole('option', { name: /Rina Putri/ })
    const down = new MouseEvent('mousedown', { bubbles: true, cancelable: true })
    row.dispatchEvent(down)
    expect(down.defaultPrevented).toBe(true)
    await fireEvent.click(row)
    expect(onpick).toHaveBeenCalledWith(options[0])
  })

  it('shows loading, empty and error text instead of the list', () => {
    const base = { id: 'pk', label: 'People', loadingText: 'Finding…', emptyText: 'Nobody.', errorText: 'Failed.' }
    const a = render(Suggestions, { props: { ...base, status: 'loading' } })
    expect(screen.getByText('Finding…')).toBeTruthy()
    a.unmount()
    const b = render(Suggestions, { props: { ...base, options: [] } })
    expect(screen.getByText('Nobody.')).toBeTruthy()
    b.unmount()
    render(Suggestions, { props: { ...base, status: 'error' } })
    expect(screen.getByRole('alert').textContent).toBe('Failed.')
    expect(screen.queryByRole('listbox')).toBeNull()
  })
})
