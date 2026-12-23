import { describe, it, expect, vi } from 'vitest'
import { render, screen, fireEvent, waitFor } from '@testing-library/svelte'
import DeletePageDialog from './DeletePageDialog.svelte'
import ToastHost from '../ui/ToastHost.svelte'
import { clearToasts } from '../ui/toast.svelte.js'
import TrashList from './TrashList.svelte'

const sampleTree = [
  { id: 1, parent_id: null, title: 'Root' },
  { id: 2, parent_id: 1, title: 'Child A' },
  { id: 3, parent_id: 2, title: 'Grandchild' },
  { id: 4, parent_id: 1, title: 'Child B' },
]

describe('DeletePageDialog', () => {
  it('names the exact number of child pages and keeps dialog open with alert on failure', async () => {
    const ondelete = vi.fn(async () => ({ ok: false, status: 500, code: 'http_error', message: 'fail' }))
    render(DeletePageDialog, {
      props: {
        open: true,
        page: { id: 1, title: 'Root' },
        pages: sampleTree,
        ondelete,
      },
    })

    expect(await screen.findByText(/Move "Root" and 3 child pages to the trash\?/)).toBeTruthy()
    await fireEvent.click(screen.getByRole('button', { name: 'Move to trash' }))
    await waitFor(() => expect(ondelete).toHaveBeenCalledTimes(1))
    expect(await screen.findByText('Page not moved to trash.')).toBeTruthy()
    expect(screen.getByRole('dialog', { name: 'Move to trash' })).toBeTruthy()
  })

  it('names zero child pages when deleting a leaf page', async () => {
    render(DeletePageDialog, {
      props: {
        open: true,
        page: { id: 3, title: 'Grandchild' },
        pages: sampleTree,
        ondelete: async () => ({ ok: true }),
      },
    })

    expect(await screen.findByText(/It has no child pages\./)).toBeTruthy()
  })
})

describe('Undo after moving to the trash', () => {
  const open = (ondelete) => {
    clearToasts()
    render(ToastHost)
    render(DeletePageDialog, { props: { open: true, page: { id: 4, title: 'Incident Notes' }, pages: sampleTree, ondelete } })
  }

  it('offers Undo when the delete hands back an undo, runs it once, and says what happened', async () => {
    const undo = vi.fn(async () => ({ ok: true }))
    open(async () => ({ ok: true, undo }))
    await fireEvent.click(await screen.findByRole('button', { name: 'Move to trash' }))
    expect(await screen.findByText('Moved "Incident Notes" to the trash.')).toBeTruthy()
    await fireEvent.click(screen.getByRole('button', { name: 'Undo' }))
    await waitFor(() => expect(undo).toHaveBeenCalledTimes(1))
    expect(await screen.findByText('Restored "Incident Notes".')).toBeTruthy()
    expect(screen.queryByText('Moved "Incident Notes" to the trash.')).toBeNull()
  })

  it('says so when Undo fails, and has no Undo without one', async () => {
    open(async () => ({ ok: true, undo: async () => ({ ok: false, status: 409, code: 'invalid', message: 'x' }) }))
    await fireEvent.click(await screen.findByRole('button', { name: 'Move to trash' }))
    await fireEvent.click(await screen.findByRole('button', { name: 'Undo' }))
    expect(await screen.findByText(/^Not restored\./)).toBeTruthy()
  })

  it('has no Undo when the delete gives none (not a space admin)', async () => {
    open(async () => ({ ok: true }))
    await fireEvent.click(await screen.findByRole('button', { name: 'Move to trash' }))
    expect(await screen.findByText('Moved "Incident Notes" to the trash.')).toBeTruthy()
    expect(screen.queryByRole('button', { name: 'Undo' })).toBeNull()
  })
})

describe('TrashList', () => {
  it('shows a ticket row with its key', () => {
    render(TrashList, { props: { pages: [{ id: 20, title: 'Login fails', key: 'ENG-42', deleted_by: 'Bob', deleted_at: 1734200000, child_count: 0 }, { id: 21, title: 'A page', key: null, deleted_by: 'Bob', deleted_at: 1734200000, child_count: 0 }] } })
    expect(screen.getByText('ENG-42')).toBeTruthy()
    expect(screen.getAllByText(/^ENG-/)).toHaveLength(1)
  })

  it('renders deleted roots with data-label attributes, child count, and actions', async () => {
    const onrestore = vi.fn()
    const onpurge = vi.fn()
    render(TrashList, {
      props: {
        pages: [
          { id: 10, title: 'Deploy', deleted_by: null, deleted_at: 1734200000, child_count: 1 },
        ],
        onrestore,
        onpurge,
      },
    })

    expect(screen.getByText('Deploy', { selector: '.title' }).closest('td').getAttribute('data-label')).toBe('Page')
    expect(screen.getByText('1 child page')).toBeTruthy()
    expect(screen.getByText('Unknown')).toBeTruthy()

    await fireEvent.click(screen.getByRole('button', { name: /Restore Deploy/ }))
    expect(onrestore).toHaveBeenCalledTimes(1)

    await fireEvent.click(screen.getByRole('button', { name: /Purge Deploy/ }))
    expect(onpurge).toHaveBeenCalledTimes(1)
  })
})
