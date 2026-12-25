import { describe, it, expect, vi } from 'vitest'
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

describe('Popover stays 8 px inside the viewport', () => {
  // jsdom has no layout: a 390 px screen, a 200 px panel and a trigger box at `left`.
  async function panelAt(left, width = 200) {
    const view = Object.getOwnPropertyDescriptor(Element.prototype, 'clientWidth')
    Object.defineProperty(document.documentElement, 'clientWidth', { configurable: true, value: 390 })
    const rect = vi.spyOn(Element.prototype, 'getBoundingClientRect').mockImplementation(function () {
      return this.classList.contains('panel') ? { width } : { left, right: left + 60 }
    })
    await open()
    const panel = document.querySelector('.panel')
    const x = left + Number.parseFloat(panel.style.left)
    rect.mockRestore()
    delete document.documentElement.clientWidth
    if (view) Object.defineProperty(Element.prototype, 'clientWidth', view)
    return x
  }

  it('keeps the start side when it fits', async () => {
    expect(await panelAt(20)).toBe(20)
  })

  it('flips to the end side near the right edge', async () => {
    expect(await panelAt(300)).toBe(160)
  })

  it('pushes in when neither side fits', async () => {
    expect(await panelAt(100, 300)).toBe(82)
  })
})
