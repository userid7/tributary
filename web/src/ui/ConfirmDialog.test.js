import { describe, it, expect, vi } from 'vitest'
import { render, screen, fireEvent } from '@testing-library/svelte'
import { tick } from 'svelte'
import ConfirmDialog from './ConfirmDialog.svelte'

const base = () => ({ open: true, title: 'Purge page', message: "This can't be undone.", confirmLabel: 'Purge', onConfirm: vi.fn() })

describe('ConfirmDialog', () => {
  it('shows title and message in a dialog and confirms', async () => {
    const p = base()
    render(ConfirmDialog, p)
    await tick()
    expect(screen.getByRole('dialog', { name: 'Purge page' })).toBeTruthy()
    expect(screen.getByText("This can't be undone.")).toBeTruthy()
    await fireEvent.click(screen.getByRole('button', { name: 'Purge' }))
    expect(p.onConfirm).toHaveBeenCalledOnce()
    await tick()
    expect(screen.queryByRole('dialog')).toBeNull()
  })

  it('opens on Cancel (the safe action), not on Close or the destructive button', async () => {
    render(ConfirmDialog, base())
    await tick()
    await tick()
    expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Cancel' }))
  })

  it('Cancel closes without confirming', async () => {
    const p = base()
    render(ConfirmDialog, p)
    await fireEvent.click(screen.getByRole('button', { name: 'Cancel' }))
    expect(p.onConfirm).not.toHaveBeenCalled()
    await tick()
    expect(screen.queryByRole('dialog')).toBeNull()
  })

  it('typeToConfirm keeps confirm disabled until the exact text is typed', async () => {
    const p = { ...base(), typeToConfirm: 'eng', title: 'Delete space', confirmLabel: 'Delete space' }
    render(ConfirmDialog, p)
    const confirm = screen.getByRole('button', { name: 'Delete space' })
    const field = screen.getByLabelText('Type eng to confirm')
    expect(confirm.disabled).toBe(true)
    await fireEvent.input(field, { target: { value: 'en' } })
    expect(confirm.disabled).toBe(true)
    await fireEvent.input(field, { target: { value: 'ENG' } })
    expect(confirm.disabled).toBe(true)
    await fireEvent.input(field, { target: { value: 'eng' } })
    expect(confirm.disabled).toBe(false)
    await fireEvent.click(confirm)
    expect(p.onConfirm).toHaveBeenCalledOnce()
  })
})
