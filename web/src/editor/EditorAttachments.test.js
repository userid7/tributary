import { describe, it, expect, vi } from 'vitest'
import { render, screen, fireEvent } from '@testing-library/svelte'
import EditorAttachments from './EditorAttachments.svelte'
import { attachments as t } from '../app/strings/attachments.js'

const files = [
  { id: 1, filename: 'shot.png', mime: 'image/png', size: 2048, url: '/files/a/shot.png', uploaded_by: { display_name: 'Rina Putri' } },
  { id: 2, filename: 'plan.pdf', mime: 'application/pdf', size: 4096, url: '/files/b/plan.pdf', uploaded_by: { display_name: 'Bayu' } },
]

describe('EditorAttachments', () => {
  it('lists files with an Insert in page button named for the file, and the two hints', async () => {
    const oninsert = vi.fn()
    render(EditorAttachments, { files, oninsert })
    expect(screen.getByRole('heading', { name: t.heading })).toBeTruthy()
    expect(screen.getByText('Rina Putri')).toBeTruthy()
    expect(screen.getByText(t.insertHint)).toBeTruthy()
    expect(screen.getByText(t.persistHint)).toBeTruthy()
    await fireEvent.click(screen.getByRole('button', { name: 'Insert plan.pdf in the page' }))
    expect(oninsert).toHaveBeenCalledWith(files[1])
  })

  it('with no files shows only the heading and the persist hint', () => {
    render(EditorAttachments, { files: [] })
    expect(screen.queryByRole('button')).toBeNull()
    expect(screen.queryByText(t.insertHint)).toBeNull()
    expect(screen.getByText(t.persistHint)).toBeTruthy()
  })
})
