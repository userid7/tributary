import { describe, it, expect, vi } from 'vitest'
import { render, screen, fireEvent } from '@testing-library/svelte'
import AttachmentSection from './AttachmentSection.svelte'

describe('AttachmentSection', () => {
  it('renders nothing for viewers and editors when empty, and renders admin empty state + lazy trashed list for space admins', async () => {
    const ontoggletrashed = vi.fn()
    const { container, rerender } = render(AttachmentSection, {
      files: [],
      uploads: [],
      canManage: false,
      isSpaceAdmin: false,
    })
    expect(container.querySelector('section')).toBeNull()

    await rerender({ files: [], uploads: [], canManage: true, isSpaceAdmin: false })
    expect(container.querySelector('section')).toBeNull()

    await rerender({
      files: [],
      uploads: [],
      canManage: true,
      isSpaceAdmin: true,
      trashedStatus: 'ready',
      trashedFiles: [],
      ontoggletrashed,
    })
    expect(screen.getByText('No files on this page.')).toBeTruthy()
    const btn = screen.getByRole('button', { name: 'Show trashed files' })
    expect(btn.getAttribute('aria-expanded')).toBe('false')
    await fireEvent.click(btn)
    expect(ontoggletrashed).toHaveBeenCalledWith(true)
    expect(await screen.findByText('No files from this page are in the trash.')).toBeTruthy()
  })
})
