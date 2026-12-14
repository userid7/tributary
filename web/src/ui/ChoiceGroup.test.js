import { describe, it, expect, vi } from 'vitest'
import { render, screen, fireEvent } from '@testing-library/svelte'
import ChoiceGroup from './ChoiceGroup.svelte'

const themeOptions = [
  { value: 'system', label: 'System' },
  { value: 'light', label: 'Light' },
  { value: 'dark', label: 'Dark' },
]

describe('ChoiceGroup', () => {
  it('renders a labelled radiogroup with radio options and handles click', async () => {
    const onchange = vi.fn()
    render(ChoiceGroup, {
      label: 'Theme',
      options: themeOptions,
      value: 'system',
      onchange,
    })

    const group = screen.getByRole('radiogroup', { name: 'Theme' })
    expect(group).toBeTruthy()

    const systemRadio = screen.getByRole('radio', { name: 'System' })
    const lightRadio = screen.getByRole('radio', { name: 'Light' })
    const darkRadio = screen.getByRole('radio', { name: 'Dark' })

    expect(systemRadio.getAttribute('aria-checked')).toBe('true')
    expect(systemRadio.getAttribute('tabindex')).toBe('0')
    expect(lightRadio.getAttribute('aria-checked')).toBe('false')
    expect(lightRadio.getAttribute('tabindex')).toBe('-1')
    expect(darkRadio.getAttribute('aria-checked')).toBe('false')

    await fireEvent.click(darkRadio)
    expect(darkRadio.getAttribute('aria-checked')).toBe('true')
    expect(darkRadio.getAttribute('tabindex')).toBe('0')
    expect(systemRadio.getAttribute('aria-checked')).toBe('false')
    expect(onchange).toHaveBeenCalledWith('dark')
  })

  it('moves selection and focus with arrow keys, Home, and End', async () => {
    const onchange = vi.fn()
    render(ChoiceGroup, {
      label: 'Theme',
      options: themeOptions,
      value: 'system',
      onchange,
    })

    const systemRadio = screen.getByRole('radio', { name: 'System' })
    const lightRadio = screen.getByRole('radio', { name: 'Light' })
    const darkRadio = screen.getByRole('radio', { name: 'Dark' })

    systemRadio.focus()
    await fireEvent.keyDown(systemRadio, { key: 'ArrowRight' })
    expect(document.activeElement).toBe(lightRadio)
    expect(lightRadio.getAttribute('aria-checked')).toBe('true')
    expect(onchange).toHaveBeenLastCalledWith('light')

    await fireEvent.keyDown(lightRadio, { key: 'ArrowDown' })
    expect(document.activeElement).toBe(darkRadio)
    expect(darkRadio.getAttribute('aria-checked')).toBe('true')
    expect(onchange).toHaveBeenLastCalledWith('dark')

    await fireEvent.keyDown(darkRadio, { key: 'ArrowRight' })
    expect(document.activeElement).toBe(systemRadio)
    expect(systemRadio.getAttribute('aria-checked')).toBe('true')
    expect(onchange).toHaveBeenLastCalledWith('system')

    await fireEvent.keyDown(systemRadio, { key: 'ArrowLeft' })
    expect(document.activeElement).toBe(darkRadio)
    expect(darkRadio.getAttribute('aria-checked')).toBe('true')

    await fireEvent.keyDown(darkRadio, { key: 'Home' })
    expect(document.activeElement).toBe(systemRadio)
    expect(systemRadio.getAttribute('aria-checked')).toBe('true')

    await fireEvent.keyDown(systemRadio, { key: 'End' })
    expect(document.activeElement).toBe(darkRadio)
    expect(darkRadio.getAttribute('aria-checked')).toBe('true')
  })

  it('respects disabled group and disabled options', async () => {
    const onchange = vi.fn()
    render(ChoiceGroup, {
      label: 'Client',
      options: [
        { value: 'claude', label: 'Claude Code' },
        { value: 'codex', label: 'Codex', disabled: true },
        { value: 'cursor', label: 'Cursor' },
      ],
      value: 'claude',
      onchange,
    })

    const claude = screen.getByRole('radio', { name: 'Claude Code' })
    const codex = screen.getByRole('radio', { name: 'Codex' })
    const cursor = screen.getByRole('radio', { name: 'Cursor' })

    expect(codex.disabled).toBe(true)
    await fireEvent.click(codex)
    expect(onchange).not.toHaveBeenCalled()

    claude.focus()
    await fireEvent.keyDown(claude, { key: 'ArrowRight' })
    expect(document.activeElement).toBe(cursor)
    expect(onchange).toHaveBeenCalledWith('cursor')
  })
})
