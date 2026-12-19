import { describe, it, expect, vi } from 'vitest'
import { render, screen, fireEvent } from '@testing-library/svelte'
import FileDrop from './FileDrop.svelte'

function fileEventData(files) {
  return {
    types: ['Files'],
    files,
    dropEffect: 'none',
  }
}

describe('FileDrop', () => {
  it('shows drop look while dragging over and emits dropped files', async () => {
    const onfiles = vi.fn()
    const { container } = render(FileDrop, {
      label: 'Drop to attach to Release checklist',
      hint: 'Up to 25 MB per file.',
      onfiles,
    })

    const region = container.querySelector('.drop-region')
    const file = new File(['hello'], 'notes.txt', { type: 'text/plain' })

    await fireEvent.dragEnter(region, { dataTransfer: fileEventData([file]) })
    expect(screen.getByText('Drop to attach to Release checklist')).toBeTruthy()
    expect(region.getAttribute('data-active')).toBe('true')

    await fireEvent.drop(region, { dataTransfer: fileEventData([file]) })
    expect(onfiles).toHaveBeenCalledWith([file], expect.anything())
    expect(screen.queryByText('Drop to attach to Release checklist')).toBeNull()
  })

  it('accepts pasted files', async () => {
    const onfiles = vi.fn()
    const { container } = render(FileDrop, {
      label: 'Drop to attach',
      onfiles,
    })

    const region = container.querySelector('.drop-region')
    const img = new File(['png'], 'shot.png', { type: 'image/png' })
    await fireEvent.paste(region, { clipboardData: { files: [img] } })
    expect(onfiles).toHaveBeenCalledWith([img], expect.anything())
  })

  it('shows no drop look when disabled and forwards disabled drops', async () => {
    const onfiles = vi.fn()
    const ondisabledrop = vi.fn()
    const { container } = render(FileDrop, {
      label: 'Drop to attach',
      disabled: true,
      onfiles,
      ondisabledrop,
    })

    const region = container.querySelector('.drop-region')
    const file = new File(['hello'], 'notes.txt')
    await fireEvent.dragEnter(region, { dataTransfer: fileEventData([file]) })
    expect(screen.queryByText('Drop to attach')).toBeNull()
    expect(region.getAttribute('data-active')).toBeNull()

    await fireEvent.drop(region, { dataTransfer: fileEventData([file]) })
    expect(onfiles).not.toHaveBeenCalled()
    expect(ondisabledrop).toHaveBeenCalledWith([file], expect.anything())
  })
})
