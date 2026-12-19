import { describe, it, expect, vi } from 'vitest'
import { render, screen, fireEvent } from '@testing-library/svelte'
import TrashedAttachments from './TrashedAttachments.svelte'

const now = Math.floor(Date.now() / 1000)

const sampleTrashed = [
  {
    id: 5,
    filename: 'old-diagram.png',
    size: 51200,
    uploaded_by: { id: 2, username: 'rina', display_name: 'Rina Putri' },
    deleted_at: now - 1800,
  },
]

describe('TrashedAttachments', () => {
  it('shows loading, empty, load failed with retry, and list with restoring and restore failed states', async () => {
    const onrestore = vi.fn()
    const onretry = vi.fn()

    const { rerender } = render(TrashedAttachments, {
      status: 'loading',
      files: [],
      onrestore,
      onretry,
    })
    expect(await screen.findByText('Loading trashed files…')).toBeTruthy()

    await rerender({ status: 'ready', files: [], onrestore, onretry })
    expect(screen.getByText('No files from this page are in the trash.')).toBeTruthy()

    await rerender({ status: 'error', files: [], onrestore, onretry })
    expect(screen.getByText("Couldn't load the trashed files.")).toBeTruthy()
    await fireEvent.click(screen.getByRole('button', { name: 'Load trashed files again' }))
    expect(onretry).toHaveBeenCalledTimes(1)

    await rerender({ status: 'ready', files: sampleTrashed, restoring: null, restoreError: '', onrestore, onretry })
    expect(screen.getByText('old-diagram.png', { selector: '.name' })).toBeTruthy()
    expect(screen.getByText(/moved to the trash/)).toBeTruthy()
    await fireEvent.click(screen.getByRole('button', { name: /Restore old-diagram\.png/ }))
    expect(onrestore).toHaveBeenCalledWith(5)

    await rerender({ status: 'ready', files: sampleTrashed, restoring: 5, restoreError: '', onrestore, onretry })
    const busyBtn = screen.getByRole('button', { name: /Restoring…/ })
    expect(busyBtn.disabled).toBe(true)

    await rerender({
      status: 'ready',
      files: sampleTrashed,
      restoring: null,
      restoreError: 'Check your connection and try again.',
      onrestore,
      onretry,
    })
    expect(screen.getByRole('alert').textContent).toContain('Not restored.')
  })
})
