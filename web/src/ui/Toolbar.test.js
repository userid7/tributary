import { describe, it, expect, vi } from 'vitest'
import { render, screen, fireEvent } from '@testing-library/svelte'
import Host from './Toolbar.test.host.svelte'

describe('Toolbar and ToolbarButton', () => {
  it('renders a labelled toolbar with roving tabindex and button states', () => {
    render(Host)
    const toolbar = screen.getByRole('toolbar', { name: 'Formatting' })
    expect(toolbar).toBeTruthy()

    const bold = screen.getByRole('button', { name: 'Bold' })
    const disabled = screen.getByRole('button', { name: 'Disabled action' })
    const italic = screen.getByRole('button', { name: 'Italic' })
    const link = screen.getByRole('button', { name: 'Insert link' })

    expect(bold.getAttribute('title')).toBe('Bold')
    expect(bold.getAttribute('aria-pressed')).toBe('false')
    expect(bold.getAttribute('tabindex')).toBe('0')

    expect(disabled.disabled).toBe(true)
    expect(disabled.getAttribute('tabindex')).toBe('-1')

    expect(italic.getAttribute('aria-pressed')).toBe('true')
    expect(italic.getAttribute('tabindex')).toBe('-1')

    expect(link.hasAttribute('aria-pressed')).toBe(false)
    expect(link.getAttribute('tabindex')).toBe('-1')
  })

  it('moves focus and roving tabindex with ArrowRight, ArrowLeft, Home, and End, skipping disabled', async () => {
    render(Host)
    const bold = screen.getByRole('button', { name: 'Bold' })
    const italic = screen.getByRole('button', { name: 'Italic' })
    const link = screen.getByRole('button', { name: 'Insert link' })

    bold.focus()
    await fireEvent.keyDown(bold, { key: 'ArrowRight' })
    expect(document.activeElement).toBe(italic)
    expect(italic.getAttribute('tabindex')).toBe('0')
    expect(bold.getAttribute('tabindex')).toBe('-1')

    await fireEvent.keyDown(italic, { key: 'End' })
    expect(document.activeElement).toBe(link)
    expect(link.getAttribute('tabindex')).toBe('0')

    await fireEvent.keyDown(link, { key: 'ArrowRight' })
    expect(document.activeElement).toBe(bold)
    expect(bold.getAttribute('tabindex')).toBe('0')

    await fireEvent.keyDown(bold, { key: 'ArrowLeft' })
    expect(document.activeElement).toBe(link)
    expect(link.getAttribute('tabindex')).toBe('0')

    await fireEvent.keyDown(link, { key: 'Home' })
    expect(document.activeElement).toBe(bold)
    expect(bold.getAttribute('tabindex')).toBe('0')
  })

  it('fires onclick, updates pressed state, and updates roving tabindex on click', async () => {
    const onaction = vi.fn()
    render(Host, { onaction })

    const bold = screen.getByRole('button', { name: 'Bold' })
    const italic = screen.getByRole('button', { name: 'Italic' })

    await fireEvent.click(italic)
    expect(onaction).toHaveBeenCalledWith('italic')
    expect(italic.getAttribute('aria-pressed')).toBe('false')
    expect(italic.getAttribute('tabindex')).toBe('0')
    expect(bold.getAttribute('tabindex')).toBe('-1')
  })
})
