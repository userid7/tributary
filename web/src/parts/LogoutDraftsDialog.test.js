import { describe, it, expect, vi } from 'vitest'
import { render, screen, fireEvent, waitFor } from '@testing-library/svelte'
import LogoutDraftsDialog from './LogoutDraftsDialog.svelte'
import LogoutDraftsShowcase from '../dev/showcase/LogoutDraftsShowcase.svelte'

describe('LogoutDraftsDialog', () => {
  it('names the count, focuses Cancel first and reports each way out', async () => {
    const onlogout = vi.fn()
    const onclose = vi.fn()
    render(LogoutDraftsDialog, { props: { count: 3, onlogout, onclose } })
    expect(screen.getByText('You have 3 unsaved drafts on this device.')).toBeTruthy()
    await waitFor(() => expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Cancel' })))
    await fireEvent.click(screen.getByRole('button', { name: 'Keep drafts and log out' }))
    expect(onlogout).toHaveBeenCalledWith(false)
    expect(onclose).toHaveBeenCalled()
  })

  it('Delete drafts and log out asks to remove them', async () => {
    const onlogout = vi.fn()
    render(LogoutDraftsDialog, { props: { count: 1, onlogout, onclose: () => {} } })
    expect(screen.getByText('You have 1 unsaved draft on this device.')).toBeTruthy()
    await fireEvent.click(screen.getByRole('button', { name: 'Delete drafts and log out' }))
    expect(onlogout).toHaveBeenCalledWith(true)
  })

  it('the Showcase opens it in both counts and only reports the choice', async () => {
    render(LogoutDraftsShowcase)
    await fireEvent.click(screen.getByRole('button', { name: 'Open with 3 drafts' }))
    expect(await screen.findByText('You have 3 unsaved drafts on this device.')).toBeTruthy()
    await fireEvent.click(screen.getByRole('button', { name: 'Keep drafts and log out' }))
    expect(await screen.findByRole('status')).toBeTruthy()
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())
  })
})
