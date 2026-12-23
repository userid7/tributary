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
    pushToast({ message: 'Stays put.' })
    await tick()
    expect(screen.getByText('Moved to the trash.')).toBeTruthy()
    await waitFor(() => expect(screen.queryByText('Moved to the trash.')).toBeNull())
    expect(screen.getByText('Stays put.')).toBeTruthy()
  })
})
