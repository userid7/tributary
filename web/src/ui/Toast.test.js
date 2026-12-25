import { describe, it, expect, beforeEach, vi } from 'vitest'
import { render, screen, fireEvent, waitFor } from '@testing-library/svelte'
import { tick } from 'svelte'
import ToastHost from './ToastHost.svelte'
import { pushToast, clearToasts } from './toast.svelte.js'

describe('Toast and ToastHost', () => {
  beforeEach(() => {
    clearToasts()
  })

  it('pushing a toast displays its message and optional action, and Dismiss removes it', async () => {
    const actionFn = vi.fn()
    render(ToastHost)

    pushToast({
      message: 'Saved as v15. 2 watchers were notified.',
      action: { label: 'View version', onclick: actionFn },
    })
    await tick()

    expect(screen.getByText('Saved as v15. 2 watchers were notified.')).toBeTruthy()
    const actionBtn = screen.getByRole('button', { name: 'View version' })
    await fireEvent.click(actionBtn)
    expect(actionFn).toHaveBeenCalledTimes(1)

    const dismissBtn = screen.getByRole('button', { name: 'Dismiss' })
    await fireEvent.click(dismissBtn)
    await tick()

    expect(screen.queryByText('Saved as v15. 2 watchers were notified.')).toBeNull()
  })

  it('a toast with a duration leaves by itself; one without stays', async () => {
    render(ToastHost)
    pushToast({ message: 'Moved to the trash.', duration: 30 })
    await tick()
    expect(screen.getByText('Moved to the trash.')).toBeTruthy()
    await waitFor(() => expect(screen.queryByText('Moved to the trash.')).toBeNull())
    pushToast({ message: 'Stays put.' })
    await tick()
    await new Promise((r) => setTimeout(r, 60))
    expect(screen.getByText('Stays put.')).toBeTruthy()
  })

  it('a new toast replaces the one on screen instead of stacking', async () => {
    render(ToastHost)
    pushToast({ message: 'Stopped watching. You won\'t get notifications for this ticket.' })
    pushToast({ message: 'Created ENG-9.' })
    await tick()
    expect(screen.getAllByRole('status')).toHaveLength(1)
    expect(screen.getByText('Created ENG-9.')).toBeTruthy()
    expect(screen.queryByText(/Stopped watching/)).toBeNull()
  })

  it('an Undo toast keeps its own 10 s timer: it leaves on time, and its timer never removes a later toast', async () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
    try {
      render(ToastHost)
      pushToast({ message: 'Moved ENG-7 to the trash.', action: { label: 'Undo', onclick: () => {} }, duration: 10_000 })
      await tick()
      vi.advanceTimersByTime(9_999)
      await tick()
      expect(screen.getByText('Moved ENG-7 to the trash.')).toBeTruthy()
      vi.advanceTimersByTime(1)
      await tick()
      expect(screen.queryByText('Moved ENG-7 to the trash.')).toBeNull()

      pushToast({ message: 'Moved ENG-8 to the trash.', action: { label: 'Undo', onclick: () => {} }, duration: 10_000 })
      vi.advanceTimersByTime(4_000)
      pushToast({ message: 'Link copied.' }) // replaces the Undo toast; its timer must not take this one away
      await tick()
      vi.advanceTimersByTime(20_000)
      await tick()
      expect(screen.getByText('Link copied.')).toBeTruthy()
    } finally {
      vi.useRealTimers()
    }
  })

  it('its timer waits while the pointer is over it or focus is in it, then runs its full time', async () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
    try {
      render(ToastHost)
      pushToast({ message: 'Moved 2 tickets.', action: { label: 'Undo', onclick: () => {} }, duration: 10_000 })
      await tick()
      const toast = screen.getByRole('status')
      const undo = screen.getByRole('button', { name: 'Undo' })

      vi.advanceTimersByTime(6_000)
      await fireEvent.pointerEnter(toast)
      vi.advanceTimersByTime(60_000)
      await tick()
      expect(screen.getByText('Moved 2 tickets.')).toBeTruthy()
      await fireEvent.focusIn(undo)
      await fireEvent.pointerLeave(toast) // focus still inside: still held
      vi.advanceTimersByTime(60_000)
      await tick()
      expect(screen.getByText('Moved 2 tickets.')).toBeTruthy()

      await fireEvent.focusOut(undo)
      vi.advanceTimersByTime(9_999)
      await tick()
      expect(screen.getByText('Moved 2 tickets.')).toBeTruthy()
      vi.advanceTimersByTime(1)
      await tick()
      expect(screen.queryByText('Moved 2 tickets.')).toBeNull()
    } finally {
      vi.useRealTimers()
    }
  })

  it('focus: true puts focus on the first button, and Escape dismisses and calls onescape', async () => {
    const onescape = vi.fn()
    render(ToastHost)
    pushToast({ message: 'Moved 2 tickets.', action: { label: 'Undo', onclick: () => {} }, focus: true, onescape })
    await tick()
    await waitFor(() => expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Undo' })))
    await fireEvent.keyDown(document.activeElement, { key: 'Escape' })
    await tick()
    expect(screen.queryByText('Moved 2 tickets.')).toBeNull()
    expect(onescape).toHaveBeenCalledTimes(1)
  })
})
