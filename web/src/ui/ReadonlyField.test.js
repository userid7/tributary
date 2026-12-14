import { describe, it, expect } from 'vitest'
import { render, screen } from '@testing-library/svelte'
import ReadonlyField from './ReadonlyField.svelte'

describe('ReadonlyField', () => {
  it('renders a visible label tied to the plain-text value without an input', () => {
    render(ReadonlyField, {
      label: 'Space key',
      value: 'eng',
    })

    const valueEl = screen.getByLabelText('Space key')
    expect(valueEl.textContent).toBe('eng')
    expect(valueEl.tagName).not.toBe('INPUT')
    expect(document.querySelector('input')).toBeNull()
  })

  it('links hint text with aria-describedby and toggles mono mode', () => {
    render(ReadonlyField, {
      label: 'Username',
      value: 'hanan',
      hint: 'Usernames cannot be changed after creation.',
      mono: true,
    })

    const valueEl = screen.getByLabelText('Username')
    expect(valueEl.dataset.mono).toBe('true')

    const describedBy = valueEl.getAttribute('aria-describedby')
    expect(describedBy).toBeTruthy()
    expect(document.getElementById(describedBy)?.textContent).toBe(
      'Usernames cannot be changed after creation.',
    )
  })
})
