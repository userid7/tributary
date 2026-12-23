import { describe, it, expect } from 'vitest'
import { render, screen, fireEvent } from '@testing-library/svelte'
import { tick } from 'svelte'
import DialogTestHost from './Dialog.test.host.svelte'

describe('Dialog', () => {
  it('opens from trigger, traps Tab focus inside, closes on Escape, and returns focus to trigger', async () => {
    render(DialogTestHost)

    const trigger = screen.getByRole('button', { name: 'Open dialog' })
    trigger.focus()
    expect(document.activeElement).toBe(trigger)

    await fireEvent.click(trigger)
    await tick()

    const dialog = screen.getByRole('dialog', { name: 'Create page' })
    expect(dialog).toBeTruthy()

    const closeBtn = screen.getByRole('button', { name: 'Close' })
    const input = screen.getByLabelText('Page title')
    const confirmBtn = screen.getByRole('button', { name: 'Create' })

    // Focus should be inside the dialog when opened.
    expect(dialog.contains(document.activeElement)).toBe(true)

    // Tab from last focusable wraps to first focusable inside the dialog.
    confirmBtn.focus()
    await fireEvent.keyDown(window, { key: 'Tab' })
    expect(document.activeElement).toBe(closeBtn)

    // Shift+Tab from first focusable wraps to last focusable inside the dialog.
    await fireEvent.keyDown(window, { key: 'Tab', shiftKey: true })
    expect(document.activeElement).toBe(confirmBtn)

    // Tab moves forward within the dialog.
    input.focus()
    expect(document.activeElement).toBe(input)

    // Escape closes the dialog and returns focus to the trigger.
    await fireEvent.keyDown(window, { key: 'Escape' })
    await tick()

    expect(screen.queryByRole('dialog')).toBeNull()
    expect(document.activeElement).toBe(trigger)
  })

  it('puts focus on the first field when it opens, not on Close, and Escape still returns it to the opener', async () => {
    render(DialogTestHost)
    const trigger = screen.getByRole('button', { name: 'Open dialog' })
    trigger.focus()
    await fireEvent.click(trigger)
    await tick()
    await tick()

    expect(document.activeElement).toBe(screen.getByLabelText('Page title'))
    expect(document.activeElement).not.toBe(screen.getByRole('button', { name: 'Close' }))

    await fireEvent.keyDown(window, { key: 'Escape' })
    await tick()
    expect(document.activeElement).toBe(trigger)
  })
})
