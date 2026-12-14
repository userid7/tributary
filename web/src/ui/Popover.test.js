import { describe, it, expect } from 'vitest'
import { render, screen, fireEvent } from '@testing-library/svelte'
import { tick } from 'svelte'
import Host from './Popover.test.host.svelte'

async function open() {
  render(Host)
  const trigger = screen.getByRole('button', { name: 'Notifications' })
  trigger.focus()
  await fireEvent.click(trigger)
  await tick()
  return trigger
}

describe('Popover', () => {
  it('opens on click, sets aria-expanded and moves focus inside', async () => {
    const trigger = await open()
    expect(trigger.getAttribute('aria-expanded')).toBe('true')
    expect(screen.getByText('No news.')).toBeTruthy()
    expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Mark all read' }))
  })

  it('Escape closes and returns focus to the trigger', async () => {
    const trigger = await open()
    await fireEvent.keyDown(window, { key: 'Escape' })
    await tick()
    expect(screen.queryByText('No news.')).toBeNull()
    expect(trigger.getAttribute('aria-expanded')).toBe('false')
    expect(document.activeElement).toBe(trigger)
  })

  it('outside click closes without stealing focus; trigger click toggles', async () => {
    const trigger = await open()
    const outside = screen.getByRole('button', { name: 'Outside' })
    outside.focus()
    await fireEvent.click(outside)
    await tick()
    expect(screen.queryByText('No news.')).toBeNull()
    expect(document.activeElement).toBe(outside)
    await fireEvent.click(trigger)
    await tick()
    expect(screen.getByText('No news.')).toBeTruthy()
    await fireEvent.click(trigger)
    await tick()
    expect(screen.queryByText('No news.')).toBeNull()
  })
})
