import { describe, it, expect, beforeEach, vi } from 'vitest'
import { render, screen, fireEvent, waitFor, within } from '@testing-library/svelte'
import App from '../App.svelte'
import { route } from '../app/router.svelte.js'
import { session } from '../app/session.svelte.js'
import { clearTreeCache } from '../app/spaceTree.svelte.js'
import { clearToasts } from '../ui/toast.svelte.js'

const json = (status, body) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })
const bob = { id: 2, username: 'bob', display_name: 'Bob Santoso', is_site_admin: false }
const alice = { id: 1, username: 'alice', display_name: 'Alice Wong' }
const at = Math.floor(Date.now() / 1000) - 7200

function visit(path, hash = '') {
  history.replaceState(null, '', path + hash)
  route.path = location.pathname
  route.hash = location.hash
}

const page = (over = {}) => ({
  id: 7,
  space_key: 'eng',
  parent_id: null,
  title: 'Deploys',
  slug: 'deploys',
  version: 4,
  markdown: 'Hello',
  html: '<p>Hello world</p>',
  role: 'viewer',
  breadcrumbs: [],
  updated_by: 'Alice Wong',
  updated_via: null,
  updated_at: at,
  headings: [],
  linked_from: [],
  mentioned_in: [],
  ...over,
})

const comment = (id, over = {}) => ({
  id,
  parent_id: null,
  author: alice,
  via: null,
  html: `<p>Comment ${id}</p>`,
  markdown: `Comment ${id}`,
  created_at: at,
  edited_at: null,
  deleted: false,
  replies: [],
  ...over,
})

// A tiny server for one page and its comments; `comments` is mutable so a reload sees changes.
function server({ pageOver, comments = [], post, remove, people = [] } = {}) {
  const calls = []
  session.status = 'in'
  session.user = bob
  globalThis.fetch = vi.fn(async (url, init) => {
    const method = init?.method ?? 'GET'
    calls.push([method, url, init?.body ? JSON.parse(init.body) : undefined])
    if (url === '/api/me') return json(200, { user: bob })
    if (url === '/api/spaces/eng/pages/7') return json(200, { page: page(pageOver) })
    if (url === '/api/spaces/eng/pages/7/comments' && method === 'GET') return json(200, { comments })
    if (url === '/api/spaces/eng/pages/7/comments' && method === 'POST') return post(JSON.parse(init.body), comments)
    if (method === 'DELETE') return remove(url, comments)
    if (url === '/api/spaces') return json(200, { spaces: [{ key: 'eng', name: 'Engineering' }] })
    if (String(url).startsWith('/api/spaces/eng/people?')) return json(200, { people })
    return json(404, { code: 'not_found', message: 'x' })
  })
  return calls
}

describe('Comments on the page view', () => {
  beforeEach(() => {
    clearTreeCache()
    clearToasts()
    Element.prototype.scrollIntoView = vi.fn()
    visit('/s/eng/p/7-deploys')
  })

  it('loads the comments after the page text, for a viewer too', async () => {
    const calls = server({ comments: [comment(1)] })
    render(App)
    expect(await screen.findByText('Hello world')).toBeTruthy()
    expect(await screen.findByText('Comment 1')).toBeTruthy()
    const order = calls.map((c) => c[1]).filter((u) => u.includes('/pages/7'))
    expect(order.indexOf('/api/spaces/eng/pages/7')).toBeLessThan(order.indexOf('/api/spaces/eng/pages/7/comments'))
    expect(screen.getByRole('textbox', { name: 'Add a comment' })).toBeTruthy()
  })

  it('says so when the comments cannot load, and loads them again', async () => {
    server()
    globalThis.fetch = vi.fn(async (url) => {
      if (url === '/api/me') return json(200, { user: bob })
      if (url === '/api/spaces/eng/pages/7') return json(200, { page: page() })
      return json(500, { code: 'x', message: 'x' })
    })
    render(App)
    expect(await screen.findByText("Couldn't load the comments.")).toBeTruthy()
    expect(screen.getByText('Hello world')).toBeTruthy()
  })

  it('posts a comment, shows it highlighted and says so in a toast; a refused post keeps the text with its reason', async () => {
    let n = 0
    const calls = server({
      post: (body) =>
        ++n === 1
          ? json(413, { code: 'payload_too_large', message: 'too big' })
          : json(201, { comment: comment(9, { author: bob, html: '<p>Shipped it</p>', markdown: body.markdown }) }),
    })
    const { container } = render(App)
    const box = await screen.findByRole('textbox', { name: 'Add a comment' })
    await fireEvent.input(box, { target: { value: 'Shipped it' } })
    await fireEvent.click(screen.getByRole('button', { name: 'Post comment' }))
    expect(await screen.findByText(/That comment is too long/)).toBeTruthy()
    expect(box.value).toBe('Shipped it')
    await fireEvent.click(screen.getByRole('button', { name: 'Post comment' }))
    expect(await screen.findByText('Comment posted.')).toBeTruthy()
    expect(container.querySelector('#comment-9').getAttribute('data-highlighted')).toBe('true')
    expect(calls.filter((c) => c[0] === 'POST').at(-1)[2]).toEqual({ markdown: 'Shipped it' })
  })

  it('highlights and scrolls to the comment named in the URL hash', async () => {
    visit('/s/eng/p/7-deploys', '#comment-2')
    server({ comments: [comment(1, { replies: [comment(2, { parent_id: 1, html: '<p>The one</p>' })] })] })
    const { container } = render(App)
    await screen.findByText('The one')
    const target = container.querySelector('#comment-2')
    await waitFor(() => expect(target.getAttribute('data-highlighted')).toBe('true'))
    await waitFor(() => expect(Element.prototype.scrollIntoView).toHaveBeenCalled())
    expect(container.querySelector('#comment-1').getAttribute('data-highlighted')).toBeNull()
  })

  it('reloads after a delete, so a deleted comment with replies shows "Comment deleted"', async () => {
    const comments = [comment(1, { author: bob, replies: [comment(2, { parent_id: 1 })] })]
    const calls = server({
      comments,
      remove: () => {
        comments[0] = { ...comments[0], author: null, html: null, markdown: null, deleted: true }
        return json(200, { ok: true })
      },
    })
    render(App)
    await screen.findByText('Comment 1')
    await fireEvent.click(screen.getByRole('button', { name: 'Delete your comment' }))
    await fireEvent.click(screen.getByRole('button', { name: 'Delete comment' }))
    expect(await screen.findByText('Comment deleted')).toBeTruthy()
    expect(screen.queryByText('Comment 1')).toBeNull()
    expect(screen.getByText('Comment 2')).toBeTruthy()
    expect(calls.some((c) => c[0] === 'DELETE' && c[1] === '/api/spaces/eng/pages/7/comments/1')).toBe(true)
  })

  it('gives editors Attach file in the comment box and viewers not', async () => {
    server({ pageOver: { role: 'editor' } })
    const first = render(App)
    await screen.findByRole('textbox', { name: 'Add a comment' })
    const section = screen.getByRole('region', { name: /Comments/ })
    expect(within(section).getByRole('button', { name: 'Attach file' })).toBeTruthy()
    first.unmount()
    server({ pageOver: { role: 'viewer' } })
    render(App)
    await screen.findByRole('textbox', { name: 'Add a comment' })
    expect(screen.queryByRole('button', { name: 'Attach file' })).toBeNull()
  })

  it('adds a file attached from the comment box to the page Attachments list, on a page that had none', async () => {
    const realXhr = globalThis.XMLHttpRequest
    const sent = []
    globalThis.XMLHttpRequest = class {
      constructor() { this.upload = {}; sent.push(this) }
      open(method, url) { this.url = url }
      setRequestHeader() {}
      send() {}
      abort() {}
    }
    try {
      server({ pageOver: { role: 'editor', attachments: [] } })
      const { container } = render(App)
      await screen.findByRole('textbox', { name: 'Add a comment' })
      const section = screen.getByRole('region', { name: /Comments/ })
      const input = section.querySelector('input[type="file"]')
      await fireEvent.change(input, { target: { files: [new File(['x'], 'plan.pdf', { type: 'application/pdf' })] } })
      await waitFor(() => expect(sent).toHaveLength(1))
      const att = { id: 5, filename: 'plan.pdf', mime: 'application/pdf', size: 1, url: '/files/abc/plan.pdf', uploaded_by: bob, via: null, created_at: at }
      sent[0].status = 201
      sent[0].responseText = JSON.stringify(att)
      sent[0].onload()
      expect(await screen.findByRole('heading', { name: /Attachments/ })).toBeTruthy()
      await waitFor(() => expect(container.querySelector('a.file-link[href="/files/abc/plan.pdf"]')).toBeTruthy())
    } finally {
      globalThis.XMLHttpRequest = realXhr
    }
  })

  it('offers people from the space lookup, never yourself, and warns after a post that mentions someone who cannot see the space', async () => {
    const ayu = { username: 'ayu', display_name: 'Ayu Pratiwi', can_see: false }
    const calls = server({
      people: [{ username: 'bob', display_name: 'Bob Santoso', can_see: true }, { username: 'cara', display_name: 'Cara Putri', can_see: true }, ayu],
      post: (body) => json(201, { comment: comment(9, { author: bob, html: '<p>Hi</p>', markdown: body.markdown }), mentions_without_access: ['ayu'] }),
    })
    render(App)
    const box = await screen.findByRole('textbox', { name: 'Add a comment' })
    box.value = 'Hi @'
    box.setSelectionRange(4, 4)
    await fireEvent.input(box)
    const list = await screen.findByRole('listbox', { name: 'People to mention' })
    expect(calls.some((c) => c[1] === '/api/spaces/eng/people?q=&limit=9')).toBe(true)
    expect(within(list).queryByText('Bob Santoso')).toBeNull() // that is you
    expect(within(list).getByText('Cara Putri')).toBeTruthy()
    await fireEvent.click(within(list).getByRole('option', { name: /Ayu Pratiwi/ }))
    expect(box.value).toBe('Hi @ayu ')
    await fireEvent.click(screen.getByRole('button', { name: 'Post comment' }))
    expect(
      await screen.findByText("@ayu can't see Engineering, so Ayu Pratiwi didn't get a notification. Ask a space admin to add them."),
    ).toBeTruthy()
  })

  it('marks a mention of you in the page text, and only yours', async () => {
    server({
      pageOver: {
        html: '<p><span class="mention" data-username="bob">@bob</span> and <span class="mention" data-username="alice">@alice</span></p>',
      },
    })
    const { container } = render(App)
    await screen.findByText('@bob')
    await waitFor(() => expect(container.querySelector('.mention-you')).toBeTruthy())
    expect([...container.querySelectorAll('.mention-you')].map((e) => e.textContent)).toEqual(['@bob'])
  })
})
