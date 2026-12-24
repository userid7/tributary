import { describe, it, expect, vi } from 'vitest'
import { render, screen, fireEvent } from '@testing-library/svelte'
import ConflictPanel from './ConflictPanel.svelte'

const none = { inline: [], lines: [] }
const props = () => ({ name: 'Alice', theirs: none, yours: none, mine: 'my text', onkeep: vi.fn(), onboth: vi.fn(), ontake: vi.fn() })

describe('ConflictPanel', () => {
  it('has no Keep both changes without a merged text, and Keep my text stays primary', () => {
    render(ConflictPanel, props())
    expect(screen.queryByRole('button', { name: 'Keep both changes' })).toBeNull()
    expect(screen.queryByText(/touch different parts of the page/)).toBeNull()
    expect(screen.getByRole('button', { name: 'Keep my text' }).getAttribute('data-variant')).toBe('primary')
  })

  it('offers Keep both changes first and primary when the edits do not overlap', async () => {
    const p = props()
    render(ConflictPanel, { ...p, merged: 'merged text' })
    const buttons = screen.getAllByRole('button').map((b) => b.textContent.trim())
    expect(buttons.indexOf('Keep both changes')).toBeLessThan(buttons.indexOf('Keep my text'))
    const both = screen.getByRole('button', { name: 'Keep both changes' })
    expect(both.getAttribute('data-variant')).toBe('primary')
    expect(screen.getByRole('button', { name: 'Keep my text' }).getAttribute('data-variant')).toBe('secondary')
    expect(document.getElementById(both.getAttribute('aria-describedby')).textContent).toBe(
      'Your edits and theirs touch different parts of the page, so both can be kept.',
    )
    await fireEvent.click(both)
    expect(p.onboth).toHaveBeenCalledOnce()
    expect(p.onkeep).not.toHaveBeenCalled()
    await fireEvent.click(screen.getByRole('button', { name: 'Keep my text' }))
    expect(p.onkeep).toHaveBeenCalledOnce()
  })

  it('shows Saving only on the button that was pressed', async () => {
    const { rerender } = render(ConflictPanel, { ...props(), merged: 'm' })
    await fireEvent.click(screen.getByRole('button', { name: 'Keep both changes' }))
    await rerender({ busy: true })
    expect(screen.getByRole('button', { name: 'Saving…' }).getAttribute('aria-busy')).toBe('true')
    expect(screen.getByRole('button', { name: 'Keep my text' })).toBeTruthy()
  })
})
