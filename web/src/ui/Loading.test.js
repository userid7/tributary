import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { render, screen } from '@testing-library/svelte'
import Loading from './Loading.svelte'

describe('Loading', () => {
  beforeEach(() => {
    vi.useFakeTimers()
  })

  afterEach(() => {
    vi.useRealTimers()
  })

  it('renders nothing for the first 300 ms and appears at 300 ms', async () => {
    render(Loading, { label: 'Loading pages...' })

    expect(screen.queryByRole('status')).toBeNull()
    expect(screen.queryByText('Loading pages...')).toBeNull()

    await vi.advanceTimersByTimeAsync(299)
    expect(screen.queryByRole('status')).toBeNull()
    expect(screen.queryByText('Loading pages...')).toBeNull()

    await vi.advanceTimersByTimeAsync(1)
    const status = screen.getByRole('status')
    expect(status.getAttribute('aria-live')).toBe('polite')
    expect(screen.getByText('Loading pages...')).toBeTruthy()
  })

  it('supports static placeholder rows variant and custom delay', async () => {
    const { container } = render(Loading, {
      label: 'Loading spaces...',
      variant: 'rows',
      rows: 4,
      delay: 300,
    })

    expect(container.querySelectorAll('.placeholder-row').length).toBe(0)

    await vi.advanceTimersByTimeAsync(300)
    expect(screen.getByRole('status')).toBeTruthy()
    expect(container.querySelectorAll('.placeholder-row').length).toBe(4)
  })
})
