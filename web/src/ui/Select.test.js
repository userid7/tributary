import { describe, it, expect, vi } from 'vitest'
import { render, screen, fireEvent } from '@testing-library/svelte'
import Select from './Select.svelte'

describe('Select', () => {
  it('renders a visible label connected to a select with options and handles change', async () => {
    const onchange = vi.fn()
    render(Select, {
      label: 'Role',
      value: 'viewer',
      options: [
        { value: 'viewer', label: 'Viewer' },
        { value: 'editor', label: 'Editor' },
        { value: 'admin', label: 'Admin' },
      ],
      onchange,
    })

    const select = screen.getByLabelText('Role')
    expect(select.tagName).toBe('SELECT')
    expect(select.value).toBe('viewer')
    expect(screen.getByRole('option', { name: 'Editor' })).toBeTruthy()

    await fireEvent.change(select, { target: { value: 'editor' } })
    expect(select.value).toBe('editor')
    expect(onchange).toHaveBeenCalledTimes(1)
  })

  it('links hint and error with aria-describedby and marks aria-invalid', () => {
    render(Select, {
      label: 'Space',
      options: ['eng', 'ops'],
      hint: 'Choose where to move this page.',
      error: 'Select a destination space.',
    })

    const select = screen.getByLabelText('Space')
    expect(select.getAttribute('aria-invalid')).toBe('true')

    const describedBy = select.getAttribute('aria-describedby')
    expect(describedBy).toBeTruthy()
    const texts = describedBy.split(' ').map((id) => document.getElementById(id)?.textContent)
    expect(texts).toContain('Choose where to move this page.')
    expect(texts).toContain('Select a destination space.')
    expect(screen.getByRole('alert').textContent).toBe('Select a destination space.')
  })

  it('supports disabled state', () => {
    render(Select, {
      label: 'Role',
      value: 'viewer',
      options: [{ value: 'viewer', label: 'Viewer' }],
      disabled: true,
    })

    const select = screen.getByLabelText('Role')
    expect(select.disabled).toBe(true)
  })
})
