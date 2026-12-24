import { describe, it, expect, beforeEach, vi } from 'vitest'
import { render, screen, fireEvent, waitFor } from '@testing-library/svelte'
import App from '../App.svelte'
import { route } from '../app/router.svelte.js'
import { session } from '../app/session.svelte.js'
import { clearTreeCache } from '../app/spaceTree.svelte.js'

const json = (status, body) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })
const user = { id: 2, username: 'bob', display_name: 'Bob', is_site_admin: false }
const space = { key: 'eng', name: 'Engineering', description: '', role: 'editor' }
const templates = [
  { name: 'Weekly sync', builtin: false, id: 7, markdown: '## Weekly sync\n\n- [ ] {{author}} on {{date}}' },
  { name: 'Meeting notes', builtin: true, id: null, markdown: '## Meeting: {{title}}' },
]

function visit(path) {
  history.replaceState(null, '', path)
  route.path = location.pathname
}

function as(handler) {
  session.status = 'in'
  session.user = user
  globalThis.fetch = vi.fn(async (url, init) => (url === '/api/me' ? json(200, { user }) : handler(url, init)) ?? json(404, { code: 'not_found', message: 'x' }))
}

const editorSurface = () =>
  waitFor(
    () => {
      const el = document.querySelector('.ProseMirror')
      if (!el?.editor) throw new Error('editor not mounted')
      return el
    },
    { timeout: 15000 },
  )
const startFrom = () => screen.findByRole('combobox', { name: 'Start from' }, { timeout: 15000 })
const posts = () => fetch.mock.calls.filter(([, init]) => init?.method === 'POST')

describe('New page: Start from', () => {
  beforeEach(() => {
    localStorage.clear()
    document.body.replaceChildren()
    clearTreeCache()
    visit('/s/eng/new')
  })

  it('starts on Blank and lists the space templates, then the built-ins', async () => {
    as((url) => (url === '/api/spaces/eng' ? json(200, { space }) : url === '/api/spaces/eng/templates' ? json(200, { templates }) : undefined))
    render(App)
    const select = await startFrom()
    await waitFor(() => expect([...select.options].map((o) => o.textContent)).toEqual(['Blank', 'Weekly sync', 'Meeting notes (built in)']))
    expect(select.value).toBe('blank')
    expect(screen.getByText(/Nothing is saved until you press Create page/)).toBeTruthy()
  })

  it('picking a template fills the editor and saves nothing; Create sends the local date', async () => {
    let posted
    as((url, init) => {
      if (url === '/api/spaces/eng') return json(200, { space })
      if (url === '/api/spaces/eng/templates') return json(200, { templates })
      if (url === '/api/spaces/eng/pages' && init?.method === 'POST') {
        posted = JSON.parse(init.body)
        return json(201, { page: { id: 9, slug: 'standup', title: 'Standup' } })
      }
    })
    render(App)
    await editorSurface()
    const select = await startFrom()
    await waitFor(() => expect(select.options.length).toBe(3))
    await fireEvent.change(select, { target: { value: '0' } })
    await waitFor(() => expect(document.querySelector('.ProseMirror').textContent).toContain('Weekly sync'))
    expect(posts()).toHaveLength(0)
    await fireEvent.input(screen.getByRole('textbox', { name: 'Title' }), { target: { value: 'Standup' } })
    await fireEvent.click(screen.getByRole('button', { name: 'Create page' }))
    await waitFor(() => expect(location.pathname).toBe('/s/eng/p/9-standup'))
    expect(posted.markdown).toContain('{{author}} on {{date}}')
    expect(posted.template_date).toMatch(/^\d{4}-\d{2}-\d{2}$/)
  })

  it('a blank page sends no template date', async () => {
    let posted
    as((url, init) => {
      if (url === '/api/spaces/eng') return json(200, { space })
      if (url === '/api/spaces/eng/templates') return json(200, { templates })
      if (url === '/api/spaces/eng/pages' && init?.method === 'POST') {
        posted = JSON.parse(init.body)
        return json(201, { page: { id: 9, slug: 'plain', title: 'Plain' } })
      }
    })
    render(App)
    await editorSurface()
    await fireEvent.input(screen.getByRole('textbox', { name: 'Title' }), { target: { value: 'Plain' } })
    await fireEvent.click(screen.getByRole('button', { name: 'Create page' }))
    await waitFor(() => expect(posted).toBeTruthy())
    expect(posted.template_date).toBeUndefined()
  })

  it('asks before replacing typed text, and Keep my text puts the choice back', async () => {
    as((url) => (url === '/api/spaces/eng' ? json(200, { space }) : url === '/api/spaces/eng/templates' ? json(200, { templates }) : undefined))
    render(App)
    const surface = await editorSurface()
    const select = await startFrom()
    await waitFor(() => expect(select.options.length).toBe(3))
    surface.editor.commands.insertContent('My own notes')
    await waitFor(() => expect(surface.textContent).toContain('My own notes'))
    await fireEvent.change(select, { target: { value: '1' } })
    expect(await screen.findByText('Replace what you typed with this template?')).toBeTruthy()
    await fireEvent.click(screen.getByRole('button', { name: 'Keep my text' }))
    expect(select.value).toBe('blank')
    expect(document.querySelector('.ProseMirror').textContent).toContain('My own notes')
    await fireEvent.change(select, { target: { value: '1' } })
    await fireEvent.click(await screen.findByRole('button', { name: 'Replace' }))
    await waitFor(() => expect(document.querySelector('.ProseMirror').textContent).toContain('Meeting: {{title}}'))
  })

  it('says so when templates do not load, and Blank still works', async () => {
    as((url) => (url === '/api/spaces/eng' ? json(200, { space }) : url === '/api/spaces/eng/templates' ? json(500, { code: 'x', message: 'x' }) : undefined))
    render(App)
    expect(await screen.findByText(/Couldn't load templates\. You can still start from a blank page\./, {}, { timeout: 15000 })).toBeTruthy()
    expect(screen.getByRole('button', { name: 'Try again' })).toBeTruthy()
    await editorSurface()
  })
})
