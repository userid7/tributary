import { describe, it, expect, beforeEach, vi } from 'vitest'
import { render, screen, fireEvent, waitFor } from '@testing-library/svelte'
import App from '../App.svelte'
import { route } from '../app/router.svelte.js'
import { session } from '../app/session.svelte.js'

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
// The first import of the Tiptap chunk can be slow when the whole suite runs in parallel.
const waitForEditor = () => waitFor(() => expect(editorEl()).toBeTruthy(), { timeout: 15000 })
const putCalls = () => globalThis.fetch.mock.calls.filter(([, init]) => init?.method === 'PUT')

describe('Edit button', () => {
  beforeEach(() => visit('/s/eng/p/7-deploys'))

  it('editors and admins get an Edit link; viewers get none', async () => {
    as(() => json(200, { page: page() }))
    const { unmount } = render(App)
    expect((await screen.findByRole('link', { name: 'Edit page' })).getAttribute('href')).toBe('/s/eng/p/7-deploys/edit')
    unmount()
    as(() => json(200, { page: page({ role: 'viewer' }) }))
    render(App)
    await screen.findByRole('heading', { name: 'Deploys' })
    expect(screen.queryByRole('link', { name: 'Edit page' })).toBeNull()
  })
})

describe('Edit page', () => {
  beforeEach(() => visit('/s/eng/p/7-deploys/edit'))

  it('hands the page files to the editor: Insert in page and Attach file are on', async () => {
    const file = { id: 3, filename: 'plan.pdf', mime: 'application/pdf', size: 4096, url: '/files/b/plan.pdf', uploaded_by: { display_name: 'Bayu' } }
    as(() => json(200, { page: page({ attachments: [file] }) }))
    render(App)
    await waitForEditor()
    expect(screen.getByRole('button', { name: 'Insert plan.pdf in the page' })).toBeTruthy()
    expect(screen.getByRole('button', { name: 'Attach file' }).disabled).toBe(false)
  })

  it('viewers cannot edit: no editor, no save', async () => {
    as(() => json(200, { page: page({ role: 'viewer' }) }))
    render(App)
    expect(await screen.findByText("You can't edit this page")).toBeTruthy()
    expect(editorEl()).toBeNull()
    expect(screen.queryByRole('button', { name: 'Save page' })).toBeNull()
  })

  it('loads the title, the Markdown in the editor and the toolbar', async () => {
    as((url) => url === '/api/spaces/eng/pages/7' && json(200, { page: page() }))
    render(App)
    expect((await screen.findByRole('textbox', { name: 'Title' }, { timeout: 15000 })).value).toBe('Deploys')
    await waitForEditor()
    expect(editorEl().querySelector('strong').textContent).toBe('world')
    expect(screen.getByRole('toolbar', { name: 'Formatting' })).toBeTruthy()
    expect(screen.getByRole('textbox', { name: 'What changed (optional)' })).toBeTruthy()
    // Save page and Cancel sit in the sticky bar (DESIGN 7.1 P10).
    expect(screen.getByRole('button', { name: 'Save page' }).closest('.save-bar')).toBeTruthy()
    expect(screen.getByRole('link', { name: 'Cancel' }).closest('.save-bar')).toBeTruthy()
  })

  it('saves title, Markdown, summary and the base version, then shows the new version', async () => {
    let put
    as((url, init) => {
      if (url === '/api/spaces/eng/pages/7' && init?.method === 'PUT') {
        put = JSON.parse(init.body)
        return json(200, { page: page({ version: 5, title: 'Deploy guide', slug: 'deploy-guide' }) })
      }
      if (url === '/api/spaces/eng/pages/7') return json(200, { page: page() })
    })
    render(App)
    await waitForEditor()
    await fireEvent.input(screen.getByRole('textbox', { name: 'Title' }), { target: { value: 'Deploy guide' } })
    await fireEvent.input(screen.getByRole('textbox', { name: 'What changed (optional)' }), { target: { value: 'Renamed' } })
    editorEl().editor.commands.setContent('# New text', { contentType: 'markdown' })
    await fireEvent.click(screen.getByRole('button', { name: 'Save page' }))
    await waitFor(() => expect(location.pathname).toBe('/s/eng/p/7-deploy-guide'))
    // Tiptap may add a trailing empty paragraph after a heading; the server normaliser trims it.
    expect({ ...put, markdown: put.markdown.trim() }).toEqual({ title: 'Deploy guide', markdown: '# New text', summary: 'Renamed', base_version: 4 })
  })

  it('a title is required', async () => {
    as((url) => url === '/api/spaces/eng/pages/7' && json(200, { page: page() }))
    render(App)
    await waitForEditor()
    await fireEvent.input(screen.getByRole('textbox', { name: 'Title' }), { target: { value: ' ' } })
    await fireEvent.click(screen.getByRole('button', { name: 'Save page' }))
    expect(await screen.findByText('Enter a title for the page.')).toBeTruthy()
    expect(putCalls()).toHaveLength(0)
  })

  it('a 409 without the diff data keeps the text and says what to do', async () => {
    as((url, init) => {
      if (init?.method === 'PUT') return json(409, { code: 'conflict', message: 'conflict', current: 5 })
      if (url === '/api/spaces/eng/pages/7') return json(200, { page: page() })
    })
    render(App)
    await waitForEditor()
    editorEl().editor.commands.setContent('my unsaved text', { contentType: 'markdown' })
    await fireEvent.click(screen.getByRole('button', { name: 'Save page' }))
    expect(await screen.findByText(/someone saved this page first/)).toBeTruthy()
    expect(editorEl().textContent).toBe('my unsaved text')
    expect(location.pathname).toBe('/s/eng/p/7-deploys/edit')
  })

  it('a failed save keeps the text and says to save again', async () => {
    as((url, init) => {
      if (init?.method === 'PUT') return json(500, { code: 'internal', message: 'x' })
      if (url === '/api/spaces/eng/pages/7') return json(200, { page: page() })
    })
    render(App)
    await waitForEditor()
    editorEl().editor.commands.setContent('keep me', { contentType: 'markdown' })
    await fireEvent.click(screen.getByRole('button', { name: 'Save page' }))
    expect(await screen.findByText(/Your changes are still here\. Check your connection/)).toBeTruthy()
    expect(editorEl().textContent).toBe('keep me')
    // The button is usable again, so the same text can be saved after the fix.
    expect(screen.getByRole('button', { name: 'Save page' }).disabled).toBe(false)
  })

  it('Cancel goes back to the page without saving', async () => {
    as(() => json(200, { page: page() }))
    render(App)
    await waitForEditor()
    expect(screen.getByRole('link', { name: 'Cancel' }).getAttribute('href')).toBe('/s/eng/p/7-deploys')
    expect(putCalls()).toHaveLength(0)
  })
})

describe('Save conflict', () => {
  const span = (op, text) => ({ op, text })
  const line = (op, text, old_no, new_no) => ({ op, text, old_no, new_no })
  const theirsPage = page({ version: 5, title: 'Deploys (Alice)', markdown: 'Hello **there**\n', updated_by: 'Alice', updated_via: 'claude' })
  const body = {
    code: 'conflict',
    message: 'conflict',
    current: 5,
    page: theirsPage,
    theirs: { inline: [span('equal', 'Hello '), span('delete', 'world'), span('insert', 'there <b>x</b>')], lines: [line('delete', 'Hello world', 1, null), line('insert', 'Hello there', null, 1)] },
    yours: { inline: [span('equal', 'my '), span('insert', 'unsaved text')], lines: [line('insert', 'my unsaved text', null, 1)] },
  }
  let puts
  async function conflicted(second = () => json(200, { page: page({ version: 6, title: 'Deploys', slug: 'deploys' }) }), extra = {}) {
    puts = []
    visit('/s/eng/p/7-deploys/edit')
    as((url, init) => {
      if (init?.method === 'PUT') {
        puts.push(JSON.parse(init.body))
        return puts.length === 1 ? json(409, { ...body, ...extra }) : second()
      }
      if (url === '/api/spaces/eng/pages/7') return json(200, { page: page() })
    })
    render(App)
    await waitForEditor()
    editorEl().editor.commands.setContent('my unsaved text', { contentType: 'markdown' })
    await fireEvent.click(screen.getByRole('button', { name: 'Save page' }))
    await screen.findByText(/Changed by Alice via claude while you were editing/)
  }

  it('replaces the editor with the diff of their changes and saves nothing', async () => {
    await conflicted()
    expect(editorEl()).toBeNull()
    expect(puts).toHaveLength(1)
    expect(screen.getByRole('tab', { name: 'Their changes' }).getAttribute('aria-selected')).toBe('true')
    expect(document.querySelector('del').textContent).toBe('world')
    // Markup in the diff is shown as text, never parsed.
    expect(document.querySelector('ins').textContent).toBe('there <b>x</b>')
    expect(document.querySelector('ins b')).toBeNull()
  })

  it('switches between their changes and yours, and between rendered and raw', async () => {
    await conflicted()
    await fireEvent.click(screen.getByRole('tab', { name: 'Your changes' }))
    expect(document.querySelector('ins').textContent).toBe('unsaved text')
    await fireEvent.click(screen.getByRole('radio', { name: 'Lines' }))
    expect(screen.getByText('my unsaved text').closest('.line').className).toContain('insert')
    await fireEvent.click(screen.getByRole('tab', { name: 'Their changes' }))
    expect(screen.getByText('Hello world').closest('.line').className).toContain('delete')
  })

  it('Keep my text saves my text on top of theirs with their version as the base', async () => {
    await conflicted()
    await fireEvent.click(screen.getByRole('button', { name: 'Keep my text' }))
    await waitFor(() => expect(location.pathname).toBe('/s/eng/p/7-deploys'))
    expect(puts).toHaveLength(2)
    expect({ ...puts[1], markdown: puts[1].markdown.trim() }).toEqual({ title: 'Deploys', markdown: 'my unsaved text', summary: '', base_version: 5 })
  })

  it('without a merged text the screen has no Keep both changes', async () => {
    await conflicted()
    expect(screen.queryByRole('button', { name: 'Keep both changes' })).toBeNull()
  })

  it('Keep both changes saves the merged text (an agent append plus my edit) on top of theirs', async () => {
    await conflicted(undefined, { merged: 'my unsaved text\n\nMira added this line meanwhile.\n' })
    await fireEvent.click(screen.getByRole('button', { name: 'Keep both changes' }))
    await waitFor(() => expect(location.pathname).toBe('/s/eng/p/7-deploys'))
    expect(puts).toHaveLength(2)
    expect(puts[1]).toEqual({ title: 'Deploys', markdown: 'my unsaved text\n\nMira added this line meanwhile.\n', summary: '', base_version: 5 })
  })

  it('Keep both changes that fails keeps the screen and the choice', async () => {
    await conflicted(() => json(500, { code: 'internal', message: 'x' }), { merged: 'merged\n' })
    await fireEvent.click(screen.getByRole('button', { name: 'Keep both changes' }))
    expect(await screen.findByText(/Your text is still here/)).toBeTruthy()
    expect(screen.getByRole('button', { name: 'Keep both changes' })).toBeTruthy()
  })

  it('Keep my text that fails keeps the screen and the text', async () => {
    await conflicted(() => json(500, { code: 'internal', message: 'x' }))
    await fireEvent.click(screen.getByRole('button', { name: 'Keep my text' }))
    expect(await screen.findByText(/Your text is still here/)).toBeTruthy()
    expect(screen.getByRole('button', { name: 'Keep my text' })).toBeTruthy()
  })

  it('Take their version asks first, then loads theirs into the editor without saving', async () => {
    await conflicted()
    await fireEvent.click(screen.getByRole('button', { name: 'Take their version' }))
    expect(screen.getByText('Drop your edits?')).toBeTruthy()
    await fireEvent.click(screen.getByRole('button', { name: 'Keep editing' }))
    expect(screen.queryByText('Drop your edits?')).toBeNull()
    expect(puts).toHaveLength(1)
    await fireEvent.click(screen.getByRole('button', { name: 'Take their version' }))
    await fireEvent.click(screen.getByRole('button', { name: 'Drop my edits' }))
    await waitForEditor()
    expect(editorEl().querySelector('strong').textContent).toBe('there')
    expect(screen.getByRole('textbox', { name: 'Title' }).value).toBe('Deploys (Alice)')
    expect(puts).toHaveLength(1)
    // The next save starts from their version.
    await fireEvent.click(screen.getByRole('button', { name: 'Save page' }))
    await waitFor(() => expect(puts).toHaveLength(2))
    expect(puts[1].base_version).toBe(5)
  })

  it('Copy my text copies the Markdown', async () => {
    await conflicted()
    const writeText = vi.fn(async () => {})
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true })
    await fireEvent.click(screen.getByRole('button', { name: 'Copy my text' }))
    await waitFor(() => expect(writeText).toHaveBeenCalled())
    expect(writeText.mock.calls[0][0].trim()).toBe('my unsaved text')
  })
})
