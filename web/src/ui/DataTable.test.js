import { describe, it, expect } from 'vitest'
import { render, screen, fireEvent } from '@testing-library/svelte'
import Host from './DataTable.test.host.svelte'

describe('DataTable', () => {
  it('renders headers and one row per item', () => {
    render(Host)
    expect(screen.getAllByRole('columnheader').map((h) => h.textContent)).toEqual(['Name', 'Role', 'Actions'])
    expect(screen.getAllByRole('row')).toHaveLength(3)
    expect(screen.getByText('Rina')).toBeTruthy()
  })

  it('labels every cell with its column name so rows can stack under 640 px', () => {
    render(Host)
    const cell = screen.getByText('editor')
    expect(cell.closest('td').getAttribute('data-label')).toBe('Role')
  })

  it('marks the actions cell so it sits at the end of the title line', () => {
    render(Host)
    const cell = screen.getByRole('button', { name: 'Remove Rina' }).closest('td')
    expect(cell.getAttribute('data-actions')).toBe('true')
    expect(screen.getByText('editor').closest('td').hasAttribute('data-actions')).toBe(false)
  })

  it('shows the confirm row under only the chosen row', async () => {
    render(Host)
    expect(screen.queryByText(/Confirm removing/)).toBeNull()
    await fireEvent.click(screen.getByRole('button', { name: 'Remove Dewi' }))
    const confirm = screen.getByText('Confirm removing Dewi')
    const rows = screen.getAllByRole('row')
    expect(rows[rows.length - 1].contains(confirm)).toBe(true)
    expect(screen.queryByText('Confirm removing Rina')).toBeNull()
  })
})
