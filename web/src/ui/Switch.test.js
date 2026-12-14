import { describe, it, expect, vi } from 'vitest'
import { render, screen, fireEvent } from '@testing-library/svelte'
import Switch from './Switch.svelte'

describe('Switch', () => {
  it('renders a visible label connected to a role="switch" button and toggles on click', async () => {
    const onchange = vi.fn()
    render(Switch, {
      label: 'Site admin',
      checked: false,
      onchange,
    })

    const sw = screen.getByRole('switch', { name: 'Site admin' })
    expect(sw.tagName).toBe('BUTTON')
    expect(sw.getAttribute('aria-checked')).toBe('false')
    expect(screen.getByLabelText('Site admin')).toBe(sw)
    expect(screen.getByText('Off')).toBeTruthy()

    await fireEvent.click(sw)
    expect(sw.getAttribute('aria-checked')).toBe('true')
    expect(screen.getByText('On')).toBeTruthy()
    expect(onchange).toHaveBeenCalledWith(true)
  })

  it('toggles when Space is pressed', async () => {
    const onchange = vi.fn()
    render(Switch, {
      label: 'Notifications',
      checked: false,
      onchange,
    })

    const sw = screen.getByRole('switch', { name: 'Notifications' })
    await fireEvent.keyDown(sw, { key: ' ' })
    expect(sw.getAttribute('aria-checked')).toBe('true')
    expect(onchange).toHaveBeenCalledWith(true)

    await fireEvent.keyDown(sw, { key: ' ' })
    expect(sw.getAttribute('aria-checked')).toBe('false')
    expect(onchange).toHaveBeenCalledWith(false)
  })

  it('respects disabled state and sets aria-describedby from describedBy', async () => {
    const onchange = vi.fn()
    render(Switch, {
      label: 'Site admin',
      checked: true,
      disabled: true,
      describedBy: 'own-account-note',
      onchange,
    })

    const sw = screen.getByRole('switch', { name: 'Site admin' })
    expect(sw.disabled).toBe(true)
    expect(sw.getAttribute('aria-describedby')).toBe('own-account-note')

    await fireEvent.click(sw)
    await fireEvent.keyDown(sw, { key: ' ' })
    expect(sw.getAttribute('aria-checked')).toBe('true')
    expect(onchange).not.toHaveBeenCalled()
  })
})
