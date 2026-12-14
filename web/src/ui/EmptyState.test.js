import { describe, it, expect, vi } from 'vitest'
import { render, screen, fireEvent } from '@testing-library/svelte'
import EmptyState from './EmptyState.svelte'

describe('EmptyState', () => {
  it('renders cause, optional title, and clickable next action', async () => {
    const onclick = vi.fn()
    render(EmptyState, {
      title: 'No pages yet',
      cause: 'This space has no pages yet.',
      action: {
        label: 'Create the first page',
        variant: 'primary',
        onclick,
      },
    })

    expect(screen.getByText('No pages yet')).toBeTruthy()
    expect(screen.getByText('This space has no pages yet.')).toBeTruthy()

    const btn = screen.getByRole('button', { name: 'Create the first page' })
    expect(btn.dataset.variant).toBe('primary')
    await fireEvent.click(btn)
    expect(onclick).toHaveBeenCalledTimes(1)
  })

  it('supports link actions and plain-text next actions', () => {
    render(EmptyState, {
      cause: 'No API keys yet.',
      action: { label: 'Connect an agent', href: '/settings/keys/new' },
    })

    const link = screen.getByRole('link', { name: 'Connect an agent' })
    expect(link.getAttribute('href')).toBe('/settings/keys/new')

    render(EmptyState, {
      cause: "You don't have any spaces yet.",
      action: 'Ask a site admin for access.',
    })
    expect(screen.getByText('Ask a site admin for access.')).toBeTruthy()
  })
})
