import { describe, it, expect, vi } from 'vitest'
import { render, screen, fireEvent } from '@testing-library/svelte'
import IconButton from './IconButton.svelte'

describe('IconButton', () => {
  it('renders a button with aria-label, title, and an aria-hidden icon', async () => {
    const onclick = vi.fn()
    render(IconButton, { icon: 'more', label: 'More actions', onclick })

    const btn = screen.getByRole('button', { name: 'More actions' })
    expect(btn.tagName).toBe('BUTTON')
    expect(btn.getAttribute('type')).toBe('button')
    expect(btn.getAttribute('title')).toBe('More actions')
    expect(btn.hasAttribute('aria-pressed')).toBe(false)
    expect(btn.hasAttribute('aria-expanded')).toBe(false)

    const svg = btn.querySelector('svg')
    expect(svg).toBeTruthy()
    expect(svg.getAttribute('aria-hidden')).toBe('true')

    await fireEvent.click(btn)
    expect(onclick).toHaveBeenCalledTimes(1)
  })

  it('exposes aria-pressed and aria-expanded when provided', () => {
    const { rerender } = render(IconButton, {
      icon: 'eye',
      label: 'Watch page',
      pressed: false,
      expanded: false,
    })

    const btn = screen.getByRole('button', { name: 'Watch page' })
    expect(btn.getAttribute('aria-pressed')).toBe('false')
    expect(btn.getAttribute('aria-expanded')).toBe('false')

    rerender({ icon: 'eye', label: 'Watch page', pressed: true, expanded: true })
    expect(btn.getAttribute('aria-pressed')).toBe('true')
    expect(btn.getAttribute('aria-expanded')).toBe('true')
  })

  it('blocks clicks when disabled', async () => {
    const onclick = vi.fn()
    render(IconButton, { icon: 'trash', label: 'Delete', disabled: true, onclick })

    const btn = screen.getByRole('button', { name: 'Delete' })
    expect(btn.disabled).toBe(true)
    await fireEvent.click(btn)
    expect(onclick).not.toHaveBeenCalled()
  })
})
