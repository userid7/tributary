import { describe, it, expect, beforeEach, vi } from 'vitest'
import { render, screen, fireEvent, waitFor } from '@testing-library/svelte'
import App from '../App.svelte'
import { route } from '../app/router.svelte.js'
import { session } from '../app/session.svelte.js'
import { clearTreeCache } from '../app/spaceTree.svelte.js'
import { clearToasts } from '../ui/toast.svelte.js'
import { build, find, anchorOf } from '../app/anchors.js'

const json = (status, body) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })
const bob = { id: 2, username: 'bob', display_name: 'Bob Santoso', is_site_admin: false }
const alice = { id: 1, username: 'alice', display_name: 'Alice Wong' }
const at = Math.floor(Date.now() / 1000) - 7200
const HTML = '<p>The deploy needs a rollback plan before Friday. A rollback plan helps.</p><pre><code>let rollback = 1</code></pre>'

function visit(path) {
  history.replaceState(null, '', path)
  route.path = location.pathname
  route.hash = location.hash
}

const page = (over = {}) => ({
  id: 7, space_key: 'eng', parent_id: null, title: 'Deploys', slug: 'deploys', version: 4, markdown: 'x', html: HTML,
  role: 'editor', breadcrumbs: [], updated_by: 'Alice Wong', updated_via: null, updated_at: at, headings: [], linked_from: [], mentioned_in: [],
  ...over,
})

const comment = (id, over = {}) => ({
  id, parent_id: null, author: alice, via: null, html: `<p>Comment ${id}</p>`, markdown: `Comment ${id}`,
  created_at: at, edited_at: null, deleted: false, replies: [], anchor: null, resolved_at: null,
  ...over,
})
// The second "rollback plan" is the one the comment is on: the text around it says so.
const anchored = (id, over = {}) =>
  comment(id, { anchor: { quote: 'rollback plan', prefix: 'before Friday. A ', suffix: ' helps.' }, ...over })

function server(comments, { put, post } = {}) {
  const calls = []
  session.status = 'in'
  session.user = bob
  globalThis.fetch = vi.fn(async (url, init) => {
    const method = init?.method ?? 'GET'
    calls.push([method, url, init?.body ? JSON.parse(init.body) : undefined])
    if (url === '/api/me') return json(200, { user: bob })
    if (url === '/api/spaces/eng/pages/7') return json(200, { page: page() })
    if (url === '/api/spaces/eng/pages/7/comments' && method === 'GET') return json(200, { comments })
    if (url === '/api/spaces/eng/pages/7/comments' && method === 'POST') return post(JSON.parse(init.body))
    if (url.endsWith('/resolved') && method === 'PUT') return put(url, JSON.parse(init.body))
    if (url === '/api/spaces') return json(200, { spaces: [{ key: 'eng', name: 'Engineering' }] })
    return json(404, { code: 'not_found', message: 'x' })
  })
  return calls
}

const select = (text, occurrence = 1) => {
  const node = document.querySelector('article.page > .content p').firstChild
  let from = -1
  for (let i = 0; i < occurrence; i++) from = node.data.indexOf(text, from + 1)
  const range = document.createRange()
  range.setStart(node, from)
  range.setEnd(node, from + text.length)
  getSelection().removeAllRanges()
  getSelection().addRange(range)
  document.dispatchEvent(new Event('selectionchange'))
}
const marks = () => [...document.querySelectorAll('mark.inline-mark')]

describe('anchors', () => {
  it('finds the occurrence whose surroundings match, and the anchor of a selection skips code', () => {
    document.body.innerHTML = `<div id="r">${HTML}</div>`
    const root = document.getElementById('r')
    const idx = build(root)
    expect(idx.text).toBe('The deploy needs a rollback plan before Friday. A rollback plan helps.')
    const hit = find(idx, { quote: 'rollback plan', prefix: 'before Friday. A ', suffix: ' helps.' })
    expect(hit.start).toBe(idx.text.lastIndexOf('rollback plan'))
    expect(find(idx, { quote: 'gone words', prefix: '', suffix: '' })).toBeNull()
    // A selection inside the code block gives no anchor; one in the text gives quote and context.
    const code = root.querySelector('code').firstChild
    const r = document.createRange()
    r.setStart(code, 4)
    r.setEnd(code, 12)
    getSelection().removeAllRanges()
    getSelection().addRange(r)
    expect(anchorOf(root)).toBeNull()
    const p = root.querySelector('p').firstChild
    r.setStart(p, 4)
    r.setEnd(p, 10)
    getSelection().removeAllRanges()
    getSelection().addRange(r)
    expect(anchorOf(root)).toEqual({ quote: 'deploy', prefix: 'The ', suffix: idx.text.slice(10, 42) })
  })
})

describe('Comments on selected text', () => {
  beforeEach(() => {
    clearTreeCache()
    clearToasts()
    Element.prototype.scrollIntoView = vi.fn()
    getSelection().removeAllRanges()
    visit('/s/eng/p/7-deploys')
  })

  it('marks the open comments, shows the quote, and says when the text has changed', async () => {
    server([
      anchored(11),
      comment(12, { anchor: { quote: 'old wording', prefix: '', suffix: '' } }),
      anchored(13, { resolved_at: at }),
    ])
    render(App)
    await waitFor(() => expect(marks().length).toBe(1))
    expect(marks()[0].textContent).toBe('rollback plan')
    expect(marks()[0].parentElement.textContent.indexOf('rollback plan')).not.toBe(marks()[0].parentElement.textContent.lastIndexOf('rollback plan'))
    expect(marks()[0].previousSibling.data).toMatch(/before Friday\. A $/)
    expect(marks()[0].getAttribute('tabindex')).toBe('0')
    expect(marks()[0].getAttribute('role')).toBe('button')
    // Comment 12's text is gone: its quote stays, with the message; comment 11 can show itself.
    expect(await screen.findByText('The text this comment was on has changed.')).toBeTruthy()
    expect(screen.getByText('old wording')).toBeTruthy()
    expect(screen.getAllByRole('button', { name: 'Show in page' })).toHaveLength(1)
  })

  it('clicking a mark, or pressing Enter on it, focuses its comment; Show in page focuses the mark', async () => {
    server([anchored(11), comment(14)])
    render(App)
    await waitFor(() => expect(marks().length).toBe(1))
    await fireEvent.click(marks()[0])
    await waitFor(() => expect(document.activeElement?.id).toBe('comment-11'))
    document.getElementById('comment-14').focus()
    await fireEvent.keyDown(marks()[0], { key: 'Enter' })
    await waitFor(() => expect(document.activeElement?.id).toBe('comment-11'))
    marks()[0].blur()
    await fireEvent.click(screen.getByRole('button', { name: 'Show in page' }))
    expect(document.activeElement).toBe(marks()[0])
  })

  it('resolving folds the thread and drops its mark; Reopen brings it back', async () => {
    const calls = server([anchored(11)], {
      put: (url, body) => json(200, { comment: { id: 11, resolved_at: body.resolved ? at : null } }),
    })
    render(App)
    await waitFor(() => expect(marks().length).toBe(1))
    await fireEvent.click(screen.getByRole('button', { name: /^Resolve/ }))
    expect(await screen.findByText('Comment resolved.')).toBeTruthy()
    expect(calls.find((c) => c[0] === 'PUT')).toEqual(['PUT', '/api/spaces/eng/pages/7/comments/11/resolved', { resolved: true }])
    await waitFor(() => expect(marks().length).toBe(0))
    const fold = screen.getByRole('button', { name: 'Resolved comments (1)' })
    expect(fold.getAttribute('aria-expanded')).toBe('false')
    expect(screen.queryByText('Comment 11')).toBeNull()
    await fireEvent.click(fold)
    expect(fold.getAttribute('aria-expanded')).toBe('true')
    await fireEvent.click(await screen.findByRole('button', { name: /^Reopen/ }))
    expect(await screen.findByText('Comment reopened.')).toBeTruthy()
    await waitFor(() => expect(marks().length).toBe(1))
    expect(screen.queryByRole('button', { name: 'Resolved comments (0)' })).toBeNull()
  })

  it('a failed resolve says so and keeps the comment open', async () => {
    server([anchored(11)], { put: () => json(500, { code: 'x', message: 'x' }) })
    render(App)
    await waitFor(() => expect(marks().length).toBe(1))
    await fireEvent.click(screen.getByRole('button', { name: /^Resolve/ }))
    expect(await screen.findByText("Couldn't resolve the comment. Check your connection and try again.")).toBeTruthy()
    expect(marks().length).toBe(1)
  })

  it('selecting text shows Comment; it opens the box with the quote and posts the anchor', async () => {
    const calls = server([], { post: (body) => json(201, { comment: { ...anchored(21), anchor: body.anchor, markdown: body.markdown, html: '<p>mine</p>' }, mentions_without_access: [] }) })
    render(App)
    await screen.findByRole('textbox', { name: 'Add a comment' })
    select('rollback plan', 2)
    const button = await screen.findByRole('button', { name: 'Comment on selection' })
    await fireEvent.click(button)
    expect(await screen.findByText('Commenting on')).toBeTruthy()
    const box = screen.getByRole('textbox', { name: 'Add a comment' })
    expect(document.activeElement).toBe(box)
    expect(document.querySelector('blockquote').textContent).toContain('rollback plan')
    await fireEvent.input(box, { target: { value: 'Who owns this?' } })
    await fireEvent.click(screen.getByRole('button', { name: 'Post comment' }))
    await waitFor(() => expect(calls.some((c) => c[0] === 'POST')).toBe(true))
    const posted = calls.find((c) => c[0] === 'POST')[2]
    expect(posted.markdown).toBe('Who owns this?')
    expect(posted.anchor.quote).toBe('rollback plan')
    expect(posted.anchor.prefix).toMatch(/before Friday\. A $/)
    expect(posted.anchor.suffix).toMatch(/^ helps\./)
    await waitFor(() => expect(screen.queryByText('Commenting on')).toBeNull())
  })

  it('Remove quote makes it an ordinary comment', async () => {
    const calls = server([], { post: (body) => json(201, { comment: comment(22, { markdown: body.markdown }), mentions_without_access: [] }) })
    render(App)
    await screen.findByRole('textbox', { name: 'Add a comment' })
    select('deploy')
    await fireEvent.click(await screen.findByRole('button', { name: 'Comment on selection' }))
    await fireEvent.click(await screen.findByRole('button', { name: 'Remove quote' }))
    expect(screen.queryByText('Commenting on')).toBeNull()
    await fireEvent.input(screen.getByRole('textbox', { name: 'Add a comment' }), { target: { value: 'Plain' } })
    await fireEvent.click(screen.getByRole('button', { name: 'Post comment' }))
    await waitFor(() => expect(calls.some((c) => c[0] === 'POST')).toBe(true))
    expect(calls.find((c) => c[0] === 'POST')[2]).toEqual({ markdown: 'Plain' })
  })

  it('Ctrl+Alt+M and the More menu item do the same as the button', async () => {
    server([])
    render(App)
    await screen.findByRole('textbox', { name: 'Add a comment' })
    select('deploy')
    await screen.findByRole('button', { name: 'Comment on selection' }) // the part has loaded
    await fireEvent.keyDown(document, { key: 'm', code: 'KeyM', ctrlKey: true, altKey: true })
    expect(await screen.findByText('Commenting on')).toBeTruthy()
    await fireEvent.click(screen.getByRole('button', { name: 'Remove quote' }))
    select('needs')
    await fireEvent.click(await screen.findByRole('button', { name: 'More' }))
    await fireEvent.click(await screen.findByRole('menuitem', { name: /Comment on selection/ }))
    expect(await screen.findByText('Commenting on')).toBeTruthy()
  })

  it('a selection in a code block offers nothing, and no selection means no menu item', async () => {
    server([])
    render(App)
    await screen.findByRole('textbox', { name: 'Add a comment' })
    const code = await waitFor(() => document.querySelector('article.page pre code').firstChild)
    const range = document.createRange()
    range.setStart(code, 4)
    range.setEnd(code, 12)
    getSelection().removeAllRanges()
    getSelection().addRange(range)
    document.dispatchEvent(new Event('selectionchange'))
    await new Promise((r) => setTimeout(r, 50))
    expect(screen.queryByRole('button', { name: 'Comment on selection' })).toBeNull()
    await fireEvent.click(screen.getByRole('button', { name: 'More' }))
    expect(screen.queryByRole('menuitem', { name: /Comment on selection/ })).toBeNull()
  })
})
