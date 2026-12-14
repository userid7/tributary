import { describe, it, expect, vi } from 'vitest'
import { render, screen, fireEvent } from '@testing-library/svelte'
import { tick } from 'svelte'
import InlineConfirm from './InlineConfirm.svelte'

const props = () => ({ message: 'They lose access at once.', confirmLabel: 'Remove member', onConfirm: vi.fn(), onCancel: vi.fn() })

describe('InlineConfirm', () => {
  it('shows the consequence and moves focus inside, onto Cancel', async () => {
    render(InlineConfirm, props())
    await tick()
    expect(screen.getByText('They lose access at once.')).toBeTruthy()
    expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Cancel' }))
  })

  it('Escape cancels', async () => {
    const p = props()
    render(InlineConfirm, p)
    await tick()
    await fireEvent.keyDown(document.activeElement, { key: 'Escape' })
    expect(p.onCancel).toHaveBeenCalledOnce()
    expect(p.onConfirm).not.toHaveBeenCalled()
  })

  it('confirm and cancel buttons call their callbacks', async () => {
    const p = props()
    render(InlineConfirm, p)
    await fireEvent.click(screen.getByRole('button', { name: 'Remove member' }))
    expect(p.onConfirm).toHaveBeenCalledOnce()
    await fireEvent.click(screen.getByRole('button', { name: 'Cancel' }))
    expect(p.onCancel).toHaveBeenCalledOnce()
  })
})
