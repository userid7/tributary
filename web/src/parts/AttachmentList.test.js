import { describe, it, expect, vi } from 'vitest'
import { render, screen, fireEvent, within } from '@testing-library/svelte'
import AttachmentList from './AttachmentList.svelte'

const now = Math.floor(Date.now() / 1000)

const sampleFiles = [
  {
    id: 1,
    filename: 'architecture.png',
    mime: 'image/png',
    size: 245760,
    url: '/files/abc/architecture.png',
    uploaded_by: { id: 2, username: 'rina', display_name: 'Rina Putri' },
    via: 'Claude Code',
    created_at: now - 3600,
  },
  {
    id: 2,
    filename: 'rollout-plan.pdf',
    mime: 'application/pdf',
    size: 2516582,
    url: '/files/def/rollout-plan.pdf',
    uploaded_by: { id: 3, username: 'bayu', display_name: 'Bayu Santoso' },
    via: null,
    created_at: now - 7200,
  },
]

describe('AttachmentList', () => {
  it('renders file rows with extension tile, size, uploader, Preview for images, and trash for editors', async () => {
    const onpreview = vi.fn()
    const ontrash = vi.fn()

    render(AttachmentList, {
      files: sampleFiles,
      canManage: true,
      onpreview,
      ontrash,
    })

    expect(screen.getByText('PNG')).toBeTruthy()
    expect(screen.getByText('PDF')).toBeTruthy()
    expect(screen.getByText('240 KB')).toBeTruthy()
    expect(screen.getByText('2.4 MB')).toBeTruthy()
    expect(screen.getByText(/Rina Putri/)).toBeTruthy()
    expect(screen.getByText(/Bayu Santoso/)).toBeTruthy()

    const previewBtn = screen.getByRole('button', { name: /Preview architecture\.png/ })
    await fireEvent.click(previewBtn)
    expect(onpreview).toHaveBeenCalledWith(sampleFiles[0])

    expect(screen.queryByRole('button', { name: /Preview rollout-plan\.pdf/ })).toBeNull()

    await fireEvent.click(screen.getByRole('button', { name: 'Move rollout-plan.pdf to trash' }))
    const strip = screen.getByRole('group', { name: /Move rollout-plan\.pdf to the trash\?/ })
    expect(within(strip).getByRole('button', { name: 'Cancel' })).toBeTruthy()

    await fireEvent.click(within(strip).getByRole('button', { name: 'Move to trash' }))
    expect(ontrash).toHaveBeenCalledWith(sampleFiles[1])
  })

  it('hides trash buttons for viewers', () => {
    render(AttachmentList, {
      files: sampleFiles,
      canManage: false,
      onpreview: () => {},
    })

    expect(screen.getByRole('link', { name: 'architecture.png' })).toBeTruthy()
    expect(screen.queryByRole('button', { name: /to trash/ })).toBeNull()
  })

  it('renders uploading, too_large, and failed rows with cancel, retry, and dismiss callbacks', async () => {
    const oncancel = vi.fn()
    const onretry = vi.fn()
    const ondismiss = vi.fn()

    render(AttachmentList, {
      files: [],
      uploads: [
        { id: 'u1', name: 'rollout-plan.pdf', loaded: 1153433, total: 2516582, state: 'uploading' },
        { id: 'u2', name: 'backup.zip', loaded: 0, total: 188743680, state: 'too_large' },
        { id: 'u3', name: 'notes.md', loaded: 0, total: 2048, state: 'failed' },
      ],
      maxMb: 25,
      canManage: true,
      oncancel,
      onretry,
      ondismiss,
    })

    expect(screen.getByRole('progressbar', { name: 'Uploading rollout-plan.pdf' })).toBeTruthy()
    expect(screen.getByText('Uploading, 1.1 of 2.4 MB')).toBeTruthy()
    await fireEvent.click(screen.getByRole('button', { name: 'Cancel upload' }))
    expect(oncancel).toHaveBeenCalledWith('u1')

    expect(screen.getByText(/Not attached: backup\.zip is 180 MB\./)).toBeTruthy()
    expect(screen.getByText(/Couldn't upload notes\.md\./)).toBeTruthy()

    await fireEvent.click(screen.getByRole('button', { name: 'Try again' }))
    expect(onretry).toHaveBeenCalledWith('u3')

    const dismissButtons = screen.getAllByRole('button', { name: 'Dismiss' })
    await fireEvent.click(dismissButtons[0])
    expect(ondismiss).toHaveBeenCalledWith('u2')
  })
})
