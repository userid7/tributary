import { describe, it, expect, afterEach, vi } from 'vitest'
import { render, screen, fireEvent, waitFor } from '@testing-library/svelte'
import SprintDialog from './SprintDialog.svelte'

describe('SprintDialog dates', () => {
  afterEach(() => vi.useRealTimers())

  // 02:38 on Dec 24 in the browser's own time zone: UTC may still be Dec 23, the sprint starts on the local day.
  const at = (y, m, d, h, min) => vi.useFakeTimers({ toFake: ['Date'], now: new Date(y, m, d, h, min) })

  it('a new sprint starts today and ends in 14 days, in local time, and both stay editable', async () => {
    at(2026, 11, 24, 2, 38)
    const onsubmit = vi.fn(async () => ({ ok: true }))
    render(SprintDialog, { open: true, mode: 'create', onsubmit })
    expect(screen.getByLabelText('Starts on').value).toBe('2026-12-24')
    expect(screen.getByLabelText('Ends on').value).toBe('2027-01-07')
    await fireEvent.input(screen.getByLabelText('Ends on'), { target: { value: '2027-01-10' } })
    await fireEvent.input(screen.getByLabelText('Name'), { target: { value: 'Sprint 20' } })
    await fireEvent.click(screen.getByRole('button', { name: 'Create sprint' }))
    await waitFor(() => expect(onsubmit).toHaveBeenCalledWith({ name: 'Sprint 20', goal: '', starts_on: '2026-12-24', ends_on: '2027-01-10' }))
  })

  it('starting an undated sprint is prefilled too, but editing one leaves the dates empty and a dated one as it is', () => {
    at(2026, 0, 31, 23, 50)
    const view = render(SprintDialog, { open: true, mode: 'start', sprint: { name: 'S', goal: '', starts_on: null, ends_on: null }, onsubmit: async () => ({ ok: true }) })
    expect(screen.getByLabelText('Starts on').value).toBe('2026-01-31')
    expect(screen.getByLabelText('Ends on').value).toBe('2026-02-14')
    view.unmount()
    const edit = render(SprintDialog, { open: true, mode: 'edit', sprint: { name: 'S', goal: '', starts_on: null, ends_on: null }, onsubmit: async () => ({ ok: true }) })
    expect(screen.getByLabelText('Starts on').value).toBe('')
    edit.unmount()
    render(SprintDialog, { open: true, mode: 'start', sprint: { name: 'S', goal: '', starts_on: '2026-03-02', ends_on: '2026-03-13' }, onsubmit: async () => ({ ok: true }) })
    expect(screen.getByLabelText('Starts on').value).toBe('2026-03-02')
    expect(screen.getByLabelText('Ends on').value).toBe('2026-03-13')
  })
})
