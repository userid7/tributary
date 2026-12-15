import { describe, it, expect, vi } from 'vitest'
import { render, screen, fireEvent } from '@testing-library/svelte'
import EditorToolbar from './EditorToolbar.svelte'
import EditorShowcase from '../dev/showcase/EditorShowcase.svelte'

describe('EditorToolbar', () => {
  it('renders labelled buttons with pressed and disabled states and calls onclick', async () => {
    const onclick = vi.fn()
    render(EditorToolbar, {
      label: 'Formatting',
      items: [
        { id: 'b', label: 'Bold', icon: 'bold', pressed: true, onclick },
        { id: 'i', label: 'Italic', icon: 'italic', gap: true, onclick },
        { id: 'l', label: 'Link', icon: 'link', disabled: true, onclick },
      ],
    })
    expect(screen.getByRole('toolbar', { name: 'Formatting' })).toBeTruthy()
    expect(screen.getByRole('button', { name: 'Bold' }).getAttribute('aria-pressed')).toBe('true')
    expect(screen.getByRole('button', { name: 'Italic' }).getAttribute('aria-pressed')).toBe('false')
    expect(screen.getByRole('button', { name: 'Link' }).disabled).toBe(true)
    await fireEvent.click(screen.getByRole('button', { name: 'Italic' }))
    expect(onclick).toHaveBeenCalledTimes(1)
  })

  it('is one tab stop and moves with the arrow keys', async () => {
    render(EditorToolbar, {
      label: 'Formatting',
      items: [
        { id: 'b', label: 'Bold', icon: 'bold' },
        { id: 'i', label: 'Italic', icon: 'italic' },
      ],
    })
    const [bold, italic] = screen.getAllByRole('button')
    expect([bold.tabIndex, italic.tabIndex]).toEqual([0, -1])
    bold.focus()
    await fireEvent.keyDown(bold, { key: 'ArrowRight' })
    expect(document.activeElement).toBe(italic)
  })
})

describe('EditorShowcase', () => {
  it('shows the toolbar states and the save messages', async () => {
    render(EditorShowcase)
    expect(screen.getAllByRole('toolbar', { name: 'Formatting' })).toHaveLength(3)
    expect(screen.getByText(/someone saved this page first/)).toBeTruthy()
    expect(await screen.findAllByRole('toolbar', { name: 'Formatting' }, { timeout: 15000 })).toBeTruthy()
  })
})
