import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { render, screen, fireEvent } from '@testing-library/svelte'
import CopyButton from './CopyButton.svelte'

describe('CopyButton', () => {
  let writeText

  beforeEach(() => {
    vi.useFakeTimers()
    writeText = vi.fn().mockResolvedValue(undefined)
    vi.stubGlobal('navigator', {
      clipboard: { writeText },
    })
  })

  afterEach(() => {
    vi.useRealTimers()
    vi.unstubAllGlobals()
  })

  it('copies text via navigator.clipboard, shows Copied for 1.5 s, and announces politely', async () => {
    render(CopyButton, {
      text: 'trib_key_123',
      label: 'Copy key',
      copiedLabel: 'Copied',
      variant: 'primary',
    })

    const btn = screen.getByRole('button', { name: 'Copy key' })
    expect(btn.dataset.variant).toBe('primary')

    await fireEvent.click(btn)
    await vi.advanceTimersByTimeAsync(0)

    expect(writeText).toHaveBeenCalledWith('trib_key_123')
    expect(btn.textContent?.trim()).toBe('Copied')

    const liveRegion = document.querySelector('[aria-live="polite"]')
    expect(liveRegion?.textContent).toBe('Copied')

    await vi.advanceTimersByTimeAsync(1499)
    expect(btn.textContent?.trim()).toBe('Copied')

    await vi.advanceTimersByTimeAsync(1)
    expect(btn.textContent?.trim()).toBe('Copy key')
    expect(liveRegion?.textContent).toBe('')
  })

  it('does not copy when disabled', async () => {
    render(CopyButton, {
      text: 'secret',
      label: 'Copy',
      disabled: true,
    })

    const btn = screen.getByRole('button', { name: 'Copy' })
    expect(btn.disabled).toBe(true)

    await fireEvent.click(btn)
    expect(writeText).not.toHaveBeenCalled()
  })
})
