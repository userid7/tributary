import { describe, it, expect, vi } from 'vitest'
import { render, screen, fireEvent, waitFor } from '@testing-library/svelte'
import { tick } from 'svelte'
import { loadSpaceInfo, clearTreeCache } from '../app/spaceTree.svelte.js'
import MoveDialogTestHost from './MoveDialog.test.host.svelte'

const samplePages = [
  { id: 1, parent_id: null, title: 'Overview', slug: 'overview', position: 0 },
  { id: 2, parent_id: null, title: 'Guides', slug: 'guides', position: 1 },
  { id: 3, parent_id: 2, title: 'Setup', slug: 'setup', position: 0 },
  { id: 4, parent_id: 3, title: 'Windows', slug: 'windows', position: 0 },
  { id: 5, parent_id: 2, title: 'Deploy', slug: 'deploy', position: 1 },
  { id: 6, parent_id: null, title: 'Changelog', slug: 'changelog', position: 2 },
]

const guidesPage = { id: 2, parent_id: null, title: 'Guides', slug: 'guides' }

describe('MoveDialog', () => {
  it('disables self and subtree, updates Position select and New place preview, and submits', async () => {
    const onmove = vi.fn(async () => ({ ok: true }))
    render(MoveDialogTestHost, { page: guidesPage, pages: samplePages, onmove })

    await fireEvent.click(screen.getByRole('button', { name: 'Move to' }))
    await tick()

    expect(screen.getByRole('dialog', { name: 'Move page' })).toBeTruthy()
    expect(screen.getByRole('radio', { name: 'Guides' }).disabled).toBe(true)
    expect(screen.getByRole('radio', { name: 'Setup' }).disabled).toBe(true)
    expect(screen.getByRole('radio', { name: 'Windows' }).disabled).toBe(true)
    expect(screen.getByRole('radio', { name: 'Deploy' }).disabled).toBe(true)

    // Initially at Top level, position 1 (After Overview).
    const posSelect = screen.getByLabelText('Position')
    expect(posSelect.value).toBe('1')
    expect(screen.getByText(/eng \/ Guides/)).toBeTruthy()

    // Select Overview as new parent (has 0 children -> First).
    await fireEvent.click(screen.getByRole('radio', { name: 'Overview' }))
    expect(posSelect.value).toBe('0')
    expect(screen.getByText(/eng \/ Overview \/ Guides/)).toBeTruthy()

    // Select Changelog as parent, then choose First -> submits (6, 0).
    await fireEvent.click(screen.getByRole('radio', { name: 'Changelog' }))
    expect(screen.getByText(/eng \/ Changelog \/ Guides/)).toBeTruthy()

    await fireEvent.click(screen.getByRole('button', { name: 'Move page' }))
    await waitFor(() => expect(onmove).toHaveBeenCalledWith(6, 0))
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())
  })

  it('names the space, not its key, in the new place preview', async () => {
    vi.stubGlobal('fetch', vi.fn(async () => new Response(JSON.stringify({ space: { key: 'eng', name: 'Engineering' } }), { status: 200 })))
    await loadSpaceInfo('eng')
    render(MoveDialogTestHost, { page: guidesPage, pages: samplePages, onmove: async () => ({ ok: true }) })
    await fireEvent.click(screen.getByRole('button', { name: 'Move to' }))
    await tick()
    expect(screen.getByText(/Engineering \/ Guides/)).toBeTruthy()
    clearTreeCache()
    vi.unstubAllGlobals()
  })

  it('builds Position options for siblings (First, After each sibling) and excludes moved page', async () => {
    const setupPage = { id: 3, parent_id: 2, title: 'Setup', slug: 'setup' }
    const onmove = vi.fn(async () => ({ ok: true }))
    render(MoveDialogTestHost, { page: setupPage, pages: samplePages, onmove })

    await fireEvent.click(screen.getByRole('button', { name: 'Move to' }))
    await tick()

    // Select Top level -> siblings are Overview, Guides, Changelog.
    await fireEvent.click(screen.getByRole('radio', { name: 'Top level' }))
    const posSelect = screen.getByLabelText('Position')
    const labels = [...posSelect.querySelectorAll('option')].map((o) => o.textContent)
    expect(labels).toEqual(['First', 'After Overview', 'After Guides', 'After Changelog'])

    await fireEvent.change(posSelect, { target: { value: '2' } })
    expect(screen.getByText(/eng \/ Setup \(after Guides\)/)).toBeTruthy()

    await fireEvent.click(screen.getByRole('button', { name: 'Move page' }))
    await waitFor(() => expect(onmove).toHaveBeenCalledWith(null, 2))
  })

  it('closes on Escape and returns focus to the Move to trigger button', async () => {
    render(MoveDialogTestHost, { page: guidesPage, pages: samplePages, onmove: async () => ({ ok: true }) })

    const trigger = screen.getByRole('button', { name: 'Move to' })
    trigger.focus()
    await fireEvent.click(trigger)
    await tick()

    expect(screen.getByRole('dialog', { name: 'Move page' })).toBeTruthy()
    await fireEvent.keyDown(window, { key: 'Escape' })
    await tick()

    expect(screen.queryByRole('dialog')).toBeNull()
    expect(document.activeElement).toBe(trigger)
  })

  it('shows server errors in FormAlert without closing', async () => {
    const onmove = vi.fn(async () => ({
      ok: false,
      status: 422,
      message: 'A page cannot be moved under one of its own child pages.',
    }))
    render(MoveDialogTestHost, { page: guidesPage, pages: samplePages, onmove })

    await fireEvent.click(screen.getByRole('button', { name: 'Move to' }))
    await tick()
    await fireEvent.click(screen.getByRole('button', { name: 'Move page' }))

    expect(
      await screen.findByText('A page cannot be moved under one of its own child pages.'),
    ).toBeTruthy()
    expect(screen.getByRole('dialog', { name: 'Move page' })).toBeTruthy()
  })
})
