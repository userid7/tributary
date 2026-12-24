import { describe, it, expect, beforeEach, vi } from 'vitest'
import { render, screen, fireEvent, waitFor } from '@testing-library/svelte'
import App from '../App.svelte'
import { route } from '../app/router.svelte.js'
import { session } from '../app/session.svelte.js'
import { clearTreeCache } from '../app/spaceTree.svelte.js'
import { readDraft, writeDraft } from '../app/drafts.js'

const json = (status, body) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })
const user = { id: 2, username: 'bob', display_name: 'Bob', is_site_admin: false }

function visit(path) {
  history.replaceState(null, '', path)
  route.path = location.pathname
}

function as(handler) {
  session.status = 'in'
  session.user = user
  globalThis.fetch = vi.fn(async (url, init) => (url === '/api/me' ? json(200, { user }) : handler(url, init)) ?? json(404, { code: 'not_found', message: 'x' }))
}

const space = { key: 'eng', name: 'Engineering', description: '', role: 'editor' }
const editorSurface = () =>
  waitFor(
    () => {
      const el = document.querySelector('.ProseMirror')
      if (!el?.editor) throw new Error('editor not mounted')
      return el
    },
    { timeout: 15000 },
  )
const titleBox = () => screen.getByRole('textbox', { name: 'Title' })
const HOUR = 60 * 60 * 1000

describe('New page', () => {
  beforeEach(() => {
    localStorage.clear()
    document.body.replaceChildren()
    clearTreeCache()
    visit('/s/eng/new')
  })

  it('opens with the cursor in the Title field', { timeout: 60000 }, async () => {
    as((url) => url === '/api/spaces/eng' && json(200, { space }))
    render(App)
    await editorSurface()
    // Still there after the editor loaded: it does not steal the focus.
    expect(document.activeElement).toBe(titleBox())
  })

  it('keeps what is typed as a draft under the space and parent', async () => {
    visit('/s/eng/new?parent=3')
    as((url) => (url === '/api/spaces/eng' ? json(200, { space }) : url === '/api/spaces/eng/pages/3' ? json(200, { page: { id: 3, title: 'Runbooks', slug: 'runbooks' } }) : undefined))
    render(App)
    await editorSurface()
    expect(screen.queryByText('Unsaved changes')).toBeNull()
    await fireEvent.input(titleBox(), { target: { value: 'Rollbacks' } })
    expect(screen.getByText('Unsaved changes')).toBeTruthy()
    expect(await screen.findByText('Draft saved on this device', {}, { timeout: 4000 })).toBeTruthy()
    expect(readDraft('bob', 'newpage', 'eng:3')).toMatchObject({ title: 'Rollbacks' })
    expect(readDraft('bob', 'newpage', 'eng:root')).toBeNull()
  })

  it('offers the draft back: Restore fills the title and the editor, and Create clears it', async () => {
    writeDraft('bob', 'newpage', 'eng:root', { text: 'Draft body', title: 'Draft title' }, Date.now() - 3 * HOUR)
    let posted
    as((url, init) => {
      if (url === '/api/spaces/eng') return json(200, { space })
      if (url === '/api/spaces/eng/pages' && init?.method === 'POST') {
        posted = JSON.parse(init.body)
        return json(200, { page: { id: 9, slug: 'draft-title', title: 'Draft title' } })
      }
    })
    render(App)
    expect(await screen.findByText('You have unsaved changes from 3 hours ago.', {}, { timeout: 15000 })).toBeTruthy()
    await fireEvent.click(screen.getByRole('button', { name: 'Restore' }))
    expect(titleBox().value).toBe('Draft title')
    await waitFor(() => expect(document.querySelector('.ProseMirror').textContent).toBe('Draft body'))
    await fireEvent.click(screen.getByRole('button', { name: 'Create page' }))
    await waitFor(() => expect(location.pathname).toBe('/s/eng/p/9-draft-title'))
    expect(posted).toMatchObject({ title: 'Draft title', markdown: 'Draft body' })
    expect(readDraft('bob', 'newpage', 'eng:root')).toBeNull()
    expect(screen.queryByRole('dialog', { name: 'Leave without saving?' })).toBeNull()
  })

  it('Discard drops the draft', async () => {
    writeDraft('bob', 'newpage', 'eng:root', { text: 'Draft body', title: 'Draft title' })
    as((url) => url === '/api/spaces/eng' && json(200, { space }))
    render(App)
    await fireEvent.click(await screen.findByRole('button', { name: 'Discard' }, { timeout: 15000 }))
    expect(screen.queryByText(/You have unsaved changes from/)).toBeNull()
    expect(readDraft('bob', 'newpage', 'eng:root')).toBeNull()
    expect(titleBox().value).toBe('')
  })

  it('Cancel asks only when something was typed', async () => {
    as((url) => url === '/api/spaces/eng' && json(200, { space }))
    render(App)
    await editorSurface()
    await fireEvent.click(screen.getByRole('link', { name: 'Cancel' }))
    await waitFor(() => expect(location.pathname).toBe('/s/eng'))
    expect(screen.queryByRole('dialog', { name: 'Leave without saving?' })).toBeNull()
  })

  it('leaving with a typed title asks, and Leave keeps the draft for next time', async () => {
    as((url) => url === '/api/spaces/eng' && json(200, { space }))
    render(App)
    await editorSurface()
    await fireEvent.input(titleBox(), { target: { value: 'Half a thought' } })
    const unload = new Event('beforeunload', { cancelable: true })
    window.dispatchEvent(unload)
    expect(unload.defaultPrevented).toBe(true)
    await fireEvent.click(screen.getByRole('link', { name: 'Cancel' }))
    await screen.findByRole('dialog', { name: 'Leave without saving?' })
    await fireEvent.click(screen.getByRole('button', { name: 'Keep editing' }))
    expect(location.pathname).toBe('/s/eng/new')
    await fireEvent.click(screen.getByRole('link', { name: 'Cancel' }))
    await screen.findByRole('dialog', { name: 'Leave without saving?' })
    await fireEvent.click(screen.getByRole('button', { name: 'Leave' }))
    await waitFor(() => expect(location.pathname).toBe('/s/eng'))
    expect(readDraft('bob', 'newpage', 'eng:root')).toMatchObject({ title: 'Half a thought' })
  })

  it('a prefilled ?title= alone is not unsaved work', async () => {
    visit('/s/eng/new?title=Release%20notes')
    as((url) => url === '/api/spaces/eng' && json(200, { space }))
    render(App)
    await editorSurface()
    const unload = new Event('beforeunload', { cancelable: true })
    window.dispatchEvent(unload)
    expect(unload.defaultPrevented).toBe(false)
  })
})
