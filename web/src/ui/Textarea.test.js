import { describe, it, expect, vi } from 'vitest'
import { render, screen, fireEvent } from '@testing-library/svelte'
import Textarea from './Textarea.svelte'

describe('Textarea', () => {
  it('renders a visible label connected to a textarea', async () => {
    const oninput = vi.fn()
    render(Textarea, {
      label: 'Summary of changes',
      placeholder: 'Describe what changed',
      oninput,
    })

    const textarea = screen.getByLabelText('Summary of changes')
    expect(textarea.tagName).toBe('TEXTAREA')
    expect(textarea.getAttribute('placeholder')).toBe('Describe what changed')

    await fireEvent.input(textarea, { target: { value: 'Updated deployment notes' } })
    expect(textarea.value).toBe('Updated deployment notes')
    expect(oninput).toHaveBeenCalledTimes(1)
  })

  it('links hint and error with aria-describedby and marks aria-invalid', () => {
    render(Textarea, {
      label: 'Description',
      hint: 'Shown on the space home screen.',
      error: 'Enter at least 10 characters.',
    })

    const textarea = screen.getByLabelText('Description')
    expect(textarea.getAttribute('aria-invalid')).toBe('true')

    const describedBy = textarea.getAttribute('aria-describedby')
    expect(describedBy).toBeTruthy()
    const texts = describedBy.split(' ').map((id) => document.getElementById(id)?.textContent)
    expect(texts).toContain('Shown on the space home screen.')
    expect(texts).toContain('Enter at least 10 characters.')
    expect(screen.getByRole('alert').textContent).toBe('Enter at least 10 characters.')
  })

  it('supports disabled state', () => {
    render(Textarea, {
      label: 'Notes',
      value: 'Locked',
      disabled: true,
    })

    const textarea = screen.getByLabelText('Notes')
    expect(textarea.disabled).toBe(true)
  })
})
