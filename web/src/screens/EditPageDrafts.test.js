import { describe, it, expect, beforeEach, vi } from 'vitest'
import { render, screen, fireEvent, waitFor } from '@testing-library/svelte'
import App from '../App.svelte'
import { route } from '../app/router.svelte.js'
import { session } from '../app/session.svelte.js'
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

const page = (over = {}) => ({
  id: 7,
  space_key: 'eng',
  parent_id: null,
  title: 'Deploys',
  slug: 'deploys',
  version: 4,
  markdown: 'Hello **world**\n',
  html: '<p>Hello <strong>world</strong></p>',
  role: 'editor',
  breadcrumbs: [],
  updated_by: 'Alice',
  updated_via: null,
  updated_at: Math.floor(Date.now() / 1000) - 60,
  ...over,
})

const editorEl = () => document.querySelector('.ProseMirror')
const waitForEditor = () => waitFor(() => expect(editorEl()).toBeTruthy(), { timeout: 45000 })
const titleBox = () => screen.getByRole('textbox', { name: 'Title' })
const draft = () => readDraft('bob', 'page', 7)
const HOUR = 60 * 60 * 1000

describe('Edit page drafts', () => {
  beforeEach(() => {
    localStorage.clear()
    document.body.replaceChildren()
    visit('/s/eng/p/7-deploys/edit')
  })

  it('shows no save state until something changes, then Unsaved changes, then the draft on this device', { timeout: 60000 }, async () => {
    as((url) => url === '/api/spaces/eng/pages/7' && json(200, { page: page() }))
    render(App)
    await waitForEditor()
    expect(screen.queryByText('Unsaved changes')).toBeNull()
    expect(screen.queryByText('Draft saved on this device')).toBeNull()
    await fireEvent.input(titleBox(), { target: { value: 'Deploy guide' } })
    expect(screen.getByText('Unsaved changes')).toBeTruthy()
    expect(draft()).toBeNull()
    expect(await screen.findByText('Draft saved on this device', {}, { timeout: 4000 })).toBeTruthy()
    expect(draft()).toMatchObject({ title: 'Deploy guide', baseVersion: 4 })
    expect(draft().text).toContain('Hello')
  })

  it('typing in the editor is kept too, and typing back to the saved text drops the draft', async () => {
    as((url) => url === '/api/spaces/eng/pages/7' && json(200, { page: page() }))
    render(App)
    await waitForEditor()
    editorEl().editor.commands.insertContent('more words')
    expect(await screen.findByText('Draft saved on this device', {}, { timeout: 4000 })).toBeTruthy()
    expect(draft().text).toContain('more words')
    editorEl().editor.commands.setContent('Hello **world**\n', { contentType: 'markdown', emitUpdate: true })
    await waitFor(() => expect(draft()).toBeNull(), { timeout: 4000 })
    await waitFor(() => expect(screen.queryByText('Draft saved on this device')).toBeNull())
  })

  it('offers a draft that differs from the page: Restore puts it in and keeps its base version', async () => {
    writeDraft('bob', 'page', 7, { text: 'Draft body', title: 'Draft title', baseVersion: 3 }, Date.now() - 2 * HOUR)
    let put
    as((url, init) => {
      if (init?.method === 'PUT') {
        put = JSON.parse(init.body)
        return json(200, { page: page({ version: 5 }) })
      }
      if (url === '/api/spaces/eng/pages/7') return json(200, { page: page() })
    })
    render(App)
    expect(await screen.findByText('You have unsaved changes from 2 hours ago.', {}, { timeout: 15000 })).toBeTruthy()
    expect(titleBox().value).toBe('Deploys')
    await fireEvent.click(screen.getByRole('button', { name: 'Restore' }))
    expect(titleBox().value).toBe('Draft title')
    await waitFor(() => expect(editorEl().textContent).toBe('Draft body'))
    expect(screen.queryByText(/You have unsaved changes from/)).toBeNull()
    expect(screen.getByText('Draft saved on this device')).toBeTruthy()
    await fireEvent.click(screen.getByRole('button', { name: 'Save page' }))
    await waitFor(() => expect(put).toBeTruthy())
    expect(put).toMatchObject({ title: 'Draft title', base_version: 3 })
    expect(put.markdown.trim()).toBe('Draft body')
    await waitFor(() => expect(draft()).toBeNull())
    await waitFor(() => expect(location.pathname).toBe('/s/eng/p/7-deploys')) // the move follows the save; not into the next test
  })

  it('a restored draft on an older version goes to the conflict screen, not over the other save', async () => {
    writeDraft('bob', 'page', 7, { text: 'Draft body', title: 'Deploys', baseVersion: 3 }, Date.now() - 1000)
    const theirs = page({ version: 5, markdown: 'Theirs\n', updated_by: 'Alice' })
    as((url, init) => {
      if (init?.method === 'PUT') {
        const body = {
          code: 'conflict',
          message: 'conflict',
          current: 5,
          page: theirs,
          theirs: { inline: [], lines: [] },
          yours: { inline: [], lines: [] },
        }
        return json(409, body)
      }
      if (url === '/api/spaces/eng/pages/7') return json(200, { page: page({ version: 5 }) })
    })
    render(App)
    await fireEvent.click(await screen.findByRole('button', { name: 'Restore' }, { timeout: 15000 }))
    await fireEvent.click(screen.getByRole('button', { name: 'Save page' }))
    expect(await screen.findByText(/Changed by Alice while you were editing/)).toBeTruthy()
    expect(JSON.parse(globalThis.fetch.mock.calls.find(([, i]) => i?.method === 'PUT')[1].body).base_version).toBe(3)
  })

  it('Discard removes the draft and the notice', async () => {
    writeDraft('bob', 'page', 7, { text: 'Draft body', title: 'Deploys', baseVersion: 4 })
    as((url) => url === '/api/spaces/eng/pages/7' && json(200, { page: page() }))
    render(App)
    await fireEvent.click(await screen.findByRole('button', { name: 'Discard' }, { timeout: 15000 }))
    expect(screen.queryByText(/You have unsaved changes from/)).toBeNull()
    expect(draft()).toBeNull()
    expect(titleBox().value).toBe('Deploys')
  })

  it('a draft that repeats the saved page is not offered and is dropped', async () => {
    writeDraft('bob', 'page', 7, { text: 'Hello **world**\n', title: 'Deploys', baseVersion: 4 })
    as((url) => url === '/api/spaces/eng/pages/7' && json(200, { page: page() }))
    render(App)
    await waitForEditor()
    expect(screen.queryByText(/You have unsaved changes from/)).toBeNull()
    expect(draft()).toBeNull()
  })

  it('another user on this device does not see the draft', async () => {
    writeDraft('amy', 'page', 7, { text: 'Amy only', title: 'Amy' })
    as((url) => url === '/api/spaces/eng/pages/7' && json(200, { page: page() }))
    render(App)
    await waitForEditor()
    expect(screen.queryByText(/You have unsaved changes from/)).toBeNull()
    expect(readDraft('amy', 'page', 7)).not.toBeNull()
  })

  it('leaving with changes asks first; Keep editing stays, Leave goes and keeps the draft', async () => {
    as((url) => url === '/api/spaces/eng/pages/7' && json(200, { page: page() }))
    render(App)
    await waitForEditor()
    expect(screen.getByRole('link', { name: 'Cancel' })).toBeTruthy()
    // Clean: Cancel goes straight back.
    const clean = new Event('beforeunload', { cancelable: true })
    window.dispatchEvent(clean)
    expect(clean.defaultPrevented).toBe(false)

    await fireEvent.input(titleBox(), { target: { value: 'Deploy guide' } })
    const unload = new Event('beforeunload', { cancelable: true })
    window.dispatchEvent(unload)
    expect(unload.defaultPrevented).toBe(true)

    await fireEvent.click(screen.getByRole('link', { name: 'Cancel' }))
    expect(await screen.findByRole('dialog', { name: 'Leave without saving?' })).toBeTruthy()
    await fireEvent.click(screen.getByRole('button', { name: 'Keep editing' }))
    expect(location.pathname).toBe('/s/eng/p/7-deploys/edit')
    expect(titleBox().value).toBe('Deploy guide')

    await fireEvent.click(screen.getByRole('link', { name: 'Cancel' }))
    await screen.findByRole('dialog', { name: 'Leave without saving?' })
    await fireEvent.click(screen.getByRole('button', { name: 'Leave' }))
    await waitFor(() => expect(location.pathname).toBe('/s/eng/p/7-deploys'))
    expect(draft()).toMatchObject({ title: 'Deploy guide' })
  })

  it('Back asks too, and staying keeps the address', async () => {
    as((url) => url === '/api/spaces/eng/pages/7' && json(200, { page: page() }))
    render(App)
    await waitForEditor()
    await fireEvent.input(titleBox(), { target: { value: 'Deploy guide' } })
    history.pushState(null, '', '/s/eng/p/7-deploys')
    window.dispatchEvent(new PopStateEvent('popstate'))
    await screen.findByRole('dialog', { name: 'Leave without saving?' })
    await fireEvent.click(screen.getByRole('button', { name: 'Keep editing' }))
    expect(location.pathname).toBe('/s/eng/p/7-deploys/edit')
    expect(route.path).toBe('/s/eng/p/7-deploys/edit')
  })

  it('a successful save removes the draft and the guard lets go', async () => {
    as((url, init) => {
      if (init?.method === 'PUT') return json(200, { page: page({ version: 5, title: 'Deploy guide', slug: 'deploy-guide' }) })
      if (url === '/api/spaces/eng/pages/7') return json(200, { page: page() })
    })
    render(App)
    await waitForEditor()
    await fireEvent.input(titleBox(), { target: { value: 'Deploy guide' } })
    await waitFor(() => expect(draft()).not.toBeNull(), { timeout: 4000 })
    await fireEvent.click(screen.getByRole('button', { name: 'Save page' }))
    await waitFor(() => expect(location.pathname).toBe('/s/eng/p/7-deploy-guide'))
    expect(screen.queryByRole('dialog', { name: 'Leave without saving?' })).toBeNull()
    expect(draft()).toBeNull()
    const unload = new Event('beforeunload', { cancelable: true })
    window.dispatchEvent(unload)
    expect(unload.defaultPrevented).toBe(false)
  })

  it('a failed save keeps the draft and the guard', async () => {
    as((url, init) => {
      if (init?.method === 'PUT') return json(500, { code: 'internal', message: 'x' })
      if (url === '/api/spaces/eng/pages/7') return json(200, { page: page() })
    })
    render(App)
    await waitForEditor()
    await fireEvent.input(titleBox(), { target: { value: 'Deploy guide' } })
    await fireEvent.click(screen.getByRole('button', { name: 'Save page' }))
    await screen.findByText(/Your changes are still here/)
    const unload = new Event('beforeunload', { cancelable: true })
    window.dispatchEvent(unload)
    expect(unload.defaultPrevented).toBe(true)
    expect(draft()).toMatchObject({ title: 'Deploy guide' })
  })

  it('carries on when storage is blocked: typing works, the state stays Unsaved changes', async () => {
    const boom = () => {
      throw new Error('blocked')
    }
    vi.stubGlobal('localStorage', { getItem: boom, setItem: boom, removeItem: boom })
    try {
      as((url) => url === '/api/spaces/eng/pages/7' && json(200, { page: page() }))
      render(App)
      await waitForEditor()
      await fireEvent.input(titleBox(), { target: { value: 'Deploy guide' } })
      await new Promise((r) => setTimeout(r, 1300))
      expect(screen.getByText('Unsaved changes')).toBeTruthy()
      expect(titleBox().value).toBe('Deploy guide')
    } finally {
      vi.unstubAllGlobals()
    }
  })
})
