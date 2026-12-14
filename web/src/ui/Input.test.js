import { describe, it, expect } from 'vitest'
import { render, screen } from '@testing-library/svelte'
import Input from './Input.svelte'

describe('Input', () => {
  it('renders a visible label connected to the input', () => {
    render(Input, { label: 'Space slug', placeholder: 'eng' })

    const input = screen.getByLabelText('Space slug')
    expect(input.tagName).toBe('INPUT')
    expect(input.getAttribute('placeholder')).toBe('eng')
  })

  it('links error and hint text with aria-describedby', () => {
    render(Input, {
      label: 'Space slug',
      hint: 'Used in page URLs',
      error: 'Use 2 to 32 lowercase letters, numbers or dashes',
    })

    const input = screen.getByLabelText('Space slug')
    const describedBy = input.getAttribute('aria-describedby')
    expect(describedBy).toBeTruthy()
    expect(input.getAttribute('aria-invalid')).toBe('true')

    const ids = describedBy.split(' ')
    const texts = ids.map((id) => document.getElementById(id)?.textContent)
    expect(texts).toContain('Used in page URLs')
    expect(texts).toContain('Use 2 to 32 lowercase letters, numbers or dashes')
  })
})
