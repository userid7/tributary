import { describe, it, expect } from 'vitest'
import { render, screen, fireEvent } from '@testing-library/svelte'
import ImagePreviewDialog from './ImagePreviewDialog.svelte'

const now = Math.floor(Date.now() / 1000)

describe('ImagePreviewDialog', () => {
  it('opens with the file title, image, metadata, Download link, and closes on Escape', async () => {
    const file = {
      id: 1,
      filename: 'architecture.png',
      mime: 'image/png',
      size: 1048576,
      url: '/files/abc/architecture.png',
      uploaded_by: { id: 2, username: 'rina', display_name: 'Rina Putri' },
      created_at: now - 600,
    }

    render(ImagePreviewDialog, { file, open: true })

    const dialog = await screen.findByRole('dialog', { name: 'architecture.png' })
    expect(dialog).toBeTruthy()
    const img = screen.getByRole('img', { name: 'architecture.png' })
    expect(img.getAttribute('src')).toBe('/files/abc/architecture.png')
    expect(screen.getByText('1 MB')).toBeTruthy()
    expect(screen.getByText(/Rina Putri/)).toBeTruthy()
    expect(screen.getByRole('link', { name: 'Download' }).getAttribute('href')).toBe('/files/abc/architecture.png')

    await fireEvent.keyDown(window, { key: 'Escape' })
    expect(screen.queryByRole('dialog')).toBeNull()
  })
})
