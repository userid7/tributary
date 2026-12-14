import { describe, it, expect, vi } from 'vitest'
import { render, screen, fireEvent } from '@testing-library/svelte'
import ErrorState from './ErrorState.svelte'

describe('ErrorState', () => {
  it('renders role="alert" with title, cause, and clickable next action', async () => {
    const onclick = vi.fn()
    render(ErrorState, {
      title: "Couldn't load spaces",
      cause: 'Check your connection, or check that the server is running.',
      action: {
        label: 'Try again',
        onclick,
      },
    })

    const alert = screen.getByRole('alert')
    expect(alert.textContent).toContain("Couldn't load spaces")
    expect(alert.textContent).toContain(
      'Check your connection, or check that the server is running.',
    )

    const btn = screen.getByRole('button', { name: 'Try again' })
    await fireEvent.click(btn)
    expect(onclick).toHaveBeenCalledTimes(1)
  })

  it('supports plain-text next action', () => {
    render(ErrorState, {
      cause: "Couldn't load pages.",
      action: 'Reload the page, or check that the server is running.',
    })

    const alert = screen.getByRole('alert')
    expect(alert.textContent).toContain('Reload the page, or check that the server is running.')
  })
})
