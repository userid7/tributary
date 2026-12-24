import { describe, it, expect, vi } from 'vitest'
import { render, screen, fireEvent, waitFor } from '@testing-library/svelte'
import QuickCreate from './QuickCreate.svelte'

describe('QuickCreate', () => {
  it('sends the chosen type', async () => {
    const onsubmit = vi.fn(async () => ({ ok: true }))
    render(QuickCreate, { where: 'Sprint 14', onsubmit, open: true })
    await fireEvent.input(screen.getByPlaceholderText('What needs doing?'), { target: { value: 'A' } })
    const sel = screen.getByLabelText('Type')
    await fireEvent.change(sel, { target: { value: 'story' } })
    await fireEvent.submit(screen.getByPlaceholderText('What needs doing?').closest('form'))
    await waitFor(() => expect(onsubmit).toHaveBeenCalledWith({ title: 'A', type: 'story' }))
  })
})
