import { describe, it, expect, beforeEach, vi } from 'vitest'
import { render, screen, fireEvent, waitFor } from '@testing-library/svelte'
import CreateTicketDialog from './CreateTicketDialog.svelte'
import { route, go } from '../app/router.svelte.js'
import { readDraft, writeDraft } from '../app/drafts.js'

const json = (status, body) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })
const HOUR = 60 * 60 * 1000
// The description is the rich editor, loaded in its own chunk after the dialog opens.
const editorSurface = () =>
  waitFor(
    () => {
      const el = document.querySelector('.ProseMirror')
      if (!el?.editor) throw new Error('editor not mounted')
      return el
    },
    { timeout: 60000 },
  )

function mount(props = {}) {
  globalThis.fetch = vi.fn(async (url) => {
    if (url.startsWith('/api/spaces/eng/tickets?')) return json(200, { tickets: [], next_cursor: null })
    if (url === '/api/spaces/eng/sprints') return json(200, { sprints: [] })
    if (url === '/api/spaces/eng/ticket-fields') return json(200, { fields: [] })
    return json(404, { code: 'not_found', message: 'x' })
  })
  return render(CreateTicketDialog, { open: true, spaceKey: 'eng', statuses: [], me: 'bob', oncreate: async () => ({ ok: true }), ...props })
}

describe('Create ticket drafts', () => {
  beforeEach(() => {
    localStorage.clear()
    document.body.replaceChildren()
    history.replaceState(null, '', '/s/eng/tickets')
    route.path = '/s/eng/tickets'
  })

  it('keeps the title and description as a draft for the space', { timeout: 90000 }, async () => {
    mount()
    await fireEvent.input(screen.getByLabelText(/^Title/), { target: { value: 'Fix login' } })
    ;(await editorSurface()).editor.commands.setContent('Steps to repeat', { contentType: 'markdown' })
    await waitFor(() => expect(readDraft('bob', 'ticket', 'new:eng')).toMatchObject({ title: 'Fix login', text: 'Steps to repeat' }), { timeout: 4000 })
  })

  it('offers an older draft back; Restore fills both fields, Discard removes it', { timeout: 90000 }, async () => {
    writeDraft('bob', 'ticket', 'new:eng', { text: 'Old steps', title: 'Old title' }, Date.now() - 5 * HOUR)
    const { unmount } = mount()
    expect(screen.getByText('You have unsaved changes from 5 hours ago.')).toBeTruthy()
    await fireEvent.click(screen.getByRole('button', { name: 'Restore' }))
    expect(screen.getByLabelText(/^Title/).value).toBe('Old title')
    await waitFor(() => expect(document.querySelector('.ProseMirror')?.textContent).toBe('Old steps'), { timeout: 60000 })
    unmount()
    document.body.replaceChildren()
    mount()
    await fireEvent.click(screen.getByRole('button', { name: 'Discard' }))
    expect(readDraft('bob', 'ticket', 'new:eng')).toBeNull()
    expect(screen.queryByText(/You have unsaved changes from/)).toBeNull()
  })

  it('creating the ticket removes the draft', async () => {
    mount()
    await fireEvent.input(screen.getByLabelText(/^Title/), { target: { value: 'Fix login' } })
    await waitFor(() => expect(readDraft('bob', 'ticket', 'new:eng')).not.toBeNull(), { timeout: 4000 })
    await fireEvent.click(screen.getByRole('button', { name: 'Create ticket' }))
    await waitFor(() => expect(readDraft('bob', 'ticket', 'new:eng')).toBeNull())
  })

  it('an open dialog with text asks before the page is left; an empty one does not', async () => {
    mount()
    go('/s/eng')
    expect(route.path).toBe('/s/eng')
    route.path = '/s/eng/tickets'
    history.replaceState(null, '', '/s/eng/tickets')
    await fireEvent.input(screen.getByLabelText(/^Title/), { target: { value: 'Fix login' } })
    go('/s/eng')
    expect(await screen.findByRole('dialog', { name: 'Leave without saving?' })).toBeTruthy()
    expect(route.path).toBe('/s/eng/tickets')
    await fireEvent.click(screen.getByRole('button', { name: 'Keep editing' }))
  })
})
