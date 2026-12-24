// Review finding M9: typing [[ opens a picker of the space's page titles and inserts [[Title]].
import { describe, it, expect, vi, beforeEach } from 'vitest'
import { render, screen, fireEvent, waitFor, within } from '@testing-library/svelte'
import Editor from './Editor.svelte'
import { toolbar } from '../app/strings/editor.js'
import { clearTreeCache } from '../app/spaceTree.svelte.js'

const tree = [
  { id: 1, parent_id: null, title: 'Release notes', slug: 'release-notes', position: 0 },
  { id: 2, parent_id: null, title: 'Review checklist', slug: 'review-checklist', position: 1 },
  { id: 3, parent_id: 1, title: 'Runbooks', slug: 'runbooks', position: 0 },
]
const json = (status, body) => new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })

async function open(markdown = 'See ', props = {}) {
  const r = render(Editor, { markdown, labels: toolbar, spaceKey: 'eng', ...props })
  const surface = await waitFor(
    () => {
      const el = document.querySelector('.ProseMirror')
      if (!el) throw new Error('editor not mounted')
      return el
    },
    { timeout: 15000 },
  )
  return { ...r, surface, editor: surface.editor }
}
const typeAt = (editor, text) => editor.chain().focus('end').insertContent(text).run()

describe('Editor [[ page picker', () => {
  let calls
  let searchHits
  beforeEach(() => {
    clearTreeCache()
    calls = []
    searchHits = []
    globalThis.fetch = vi.fn(async (url) => {
      calls.push(url)
      if (url === '/api/spaces/eng/tree') return json(200, { pages: tree })
      if (String(url).startsWith('/api/search?q=')) return json(200, { results: searchHits, has_more: false, comments: [] })
      return json(404, { code: 'not_found', message: 'x' })
    })
  })

  it('does not load the page list until [[ is typed', async () => {
    const { editor } = await open()
    typeAt(editor, 'plain words')
    expect(calls).toEqual([])
    expect(screen.queryByRole('listbox')).toBeNull()
  })

  it('opens on [[ and filters by what follows', async () => {
    const { editor } = await open()
    typeAt(editor, '[[')
    const list = await screen.findByRole('listbox', { name: toolbar.pageLinkList })
    expect(within(list).getAllByRole('option').map((o) => o.textContent.trim())).toEqual(['Release notes', 'Review checklist', 'Runbooks'])
    typeAt(editor, 'rev')
    await waitFor(() => expect(within(screen.getByRole('listbox')).getAllByRole('option').map((o) => o.textContent.trim())).toEqual(['Review checklist']))
    expect(calls.filter((u) => u === '/api/spaces/eng/tree')).toHaveLength(1)
  })

  it('moves with the arrow keys and inserts [[Title]] on Enter', async () => {
    const { editor, surface } = await open()
    typeAt(editor, '[[re')
    await screen.findByRole('listbox')
    expect(surface.getAttribute('aria-activedescendant')).toMatch(/-0$/)
    await fireEvent.keyDown(surface, { key: 'ArrowDown' })
    expect(surface.getAttribute('aria-activedescendant')).toMatch(/-1$/)
    await fireEvent.keyDown(surface, { key: 'Enter' })
    await waitFor(() => expect(editor.getMarkdown().trim()).toBe('See [[Review checklist]]'))
    await waitFor(() => expect(screen.queryByRole('listbox')).toBeNull())
    expect(surface.querySelector('[data-raw="wikiLink"]')).toBeTruthy()
  })

  it('picks with a click', async () => {
    const { editor } = await open()
    typeAt(editor, '[[run')
    await fireEvent.click(await screen.findByRole('option', { name: 'Runbooks' }))
    await waitFor(() => expect(editor.getMarkdown().trim()).toBe('See [[Runbooks]]'))
  })

  it('Escape closes the picker and leaves the typed text alone', async () => {
    const { editor, surface } = await open()
    typeAt(editor, '[[re')
    await screen.findByRole('listbox')
    await fireEvent.keyDown(surface, { key: 'Escape' })
    await waitFor(() => expect(screen.queryByRole('listbox')).toBeNull())
    expect(editor.getText()).toContain('[[re')
  })

  it('says so when no page matches, and when the list cannot be loaded', async () => {
    const { editor } = await open()
    typeAt(editor, '[[zzz')
    expect(await screen.findByText(/No page called "zzz"/)).toBeTruthy()
  })

  it('shows the error text when the page list fails', async () => {
    clearTreeCache()
    globalThis.fetch = vi.fn(async () => json(500, { code: 'internal', message: 'x' }))
    const { editor } = await open()
    typeAt(editor, '[[')
    expect(await screen.findByText(toolbar.pageLinkError)).toBeTruthy()
  })

  it('stays out of code, and out of editors that have no space', async () => {
    const { editor } = await open('```\n\n```\n')
    editor.commands.setTextSelection(4)
    editor.commands.insertContent('[[')
    expect(screen.queryByRole('listbox')).toBeNull()
  })

  it('is off without a space key', async () => {
    const { editor } = await open('See ', { spaceKey: undefined })
    typeAt(editor, '[[')
    expect(screen.queryByRole('listbox')).toBeNull()
    expect(calls).toEqual([])
  })

  // Review2 n6: tickets are offered after the pages and insert [[KEY]].
  const hit = (id, title, number, type, extra = {}) => ({ id, slug: 'x', title, title_ranges: [], space: { key: 'eng', name: 'Eng' }, ticket: { key: `ENG-${number}`, number, type }, ...extra })

  it('lists matching tickets after the pages, with type icon and key, and inserts [[KEY]]', async () => {
    searchHits = [hit(30, 'Review the login flow', 7, 'bug'), { id: 31, title: 'A page', ticket: null }]
    const { editor, surface } = await open()
    typeAt(editor, '[[rev')
    const list = await screen.findByRole('listbox', { name: toolbar.pageLinkList })
    await waitFor(() => expect(within(list).getAllByRole('option')).toHaveLength(2), { timeout: 3000 })
    const rows = within(list).getAllByRole('option')
    expect(rows[0].textContent).toContain('Review checklist')
    expect(rows[1].textContent).toContain('ENG-7')
    expect(rows[1].textContent).toContain('Review the login flow')
    expect(within(rows[1]).getByRole('img', { name: 'Bug' })).toBeTruthy()
    expect(within(list).getByText('Tickets')).toBeTruthy()
    expect(calls.some((u) => String(u).startsWith('/api/search?q=rev&space=eng'))).toBe(true)
    await fireEvent.keyDown(surface, { key: 'ArrowDown' })
    await fireEvent.keyDown(surface, { key: 'Enter' })
    await waitFor(() => expect(editor.getMarkdown().trim()).toBe('See [[ENG-7]]'))
  })

  it('finds a ticket by the key typed after [[ when no page matches', async () => {
    searchHits = [hit(30, 'Fix login', 7, 'task')]
    const { editor } = await open()
    typeAt(editor, '[[ENG-7')
    const row = await screen.findByRole('option', { name: /ENG-7/ }, { timeout: 3000 })
    await fireEvent.click(row)
    await waitFor(() => expect(editor.getMarkdown().trim()).toBe('See [[ENG-7]]'))
  })

  it('asks no ticket search for an empty query, and keeps the pages when the search fails', async () => {
    const { editor } = await open()
    typeAt(editor, '[[')
    await screen.findByRole('listbox')
    expect(calls.some((u) => String(u).startsWith('/api/search'))).toBe(false)
    globalThis.fetch = vi.fn(async (url) => (url === '/api/spaces/eng/tree' ? json(200, { pages: tree }) : json(500, { code: 'internal', message: 'x' })))
    typeAt(editor, 'run')
    await waitFor(() => expect(within(screen.getByRole('listbox')).getAllByRole('option').map((o) => o.textContent.trim())).toEqual(['Runbooks']))
  })
})
