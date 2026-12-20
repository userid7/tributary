import { describe, it, expect, beforeEach, vi } from 'vitest'
import { render, screen, fireEvent, waitFor, within } from '@testing-library/svelte'
import App from '../App.svelte'
import { route } from '../app/router.svelte.js'
import { session } from '../app/session.svelte.js'
import { notices } from '../app/notifications.svelte.js'
import { clearToasts } from '../ui/toast.svelte.js'

const json = (status, body) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })
const me = { id: 2, username: 'bob', display_name: 'Bob', is_site_admin: false }
const now = Math.floor(Date.now() / 1000)

let posts
let unreadCount

function visit(path) {
  history.replaceState(null, '', path)
  route.path = location.pathname
}

// `handler(url, init)` answers the notification calls; the count and read calls are built in.
function as(handler) {
  session.status = 'in'
  session.user = me
  posts = []
  globalThis.fetch = vi.fn(async (url, init) => {
    if (url === '/api/me') return json(200, { user: me })
    if (url === '/api/me/notifications/count') return json(200, { unread: unreadCount })
    if (url === '/api/me/notifications/read') {
      posts.push(JSON.parse(init.body))
      return handler(url, init) ?? json(200, { count: 1 })
    }
    return handler(url, init) ?? json(404, { code: 'not_found', message: 'x' })
  })
}

const row = (over = {}) => ({
  id: 1,
  kind: 'edit',
  page: { id: 7, space_key: 'eng', title: 'Runbook', slug: 'runbook' },
  version: 4,
  comment_id: null,
  actor: { username: 'rina', display_name: 'Rina Putri' },
  via: null,
  created_at: now - 5,
  read_at: null,
  edit_count: 1,
  from_version: 4,
  others_count: 0,
  snippet: null,
  ...over,
})

const sentence = (title) =>
  screen
    .getByRole('link', { name: title })
    .closest('p')
    .textContent.replace(/^Unread:/, '')
    .replace(/\s+/g, ' ')
    .trim()

describe('Inbox screen', () => {
  beforeEach(() => {
    clearToasts()
    notices.unread = 0
    unreadCount = 0
    visit('/inbox')
  })

  it('words every kind and the collapsed edit forms', async () => {
    as(() =>
      json(200, {
        next_cursor: null,
        notifications: [
          row({ id: 1, edit_count: 5, from_version: 12, version: 17, others_count: 2 }),
          row({ id: 2, page: { id: 8, space_key: 'eng', title: 'Alone', slug: 'alone' }, edit_count: 3, from_version: 2, version: 4 }),
          row({ id: 3, page: { id: 9, space_key: 'eng', title: 'Pair', slug: 'pair' }, others_count: 1, edit_count: 2, from_version: 2, version: 3 }),
          row({ id: 4, page: { id: 10, space_key: 'eng', title: 'Single', slug: 'single' }, version: 6 }),
          row({ id: 5, kind: 'comment', page: { id: 11, space_key: 'eng', title: 'Notes', slug: 'notes' }, version: null, comment_id: 31, snippet: 'Looks good to me' }),
          row({ id: 6, kind: 'reply', page: { id: 12, space_key: 'eng', title: 'Plan', slug: 'plan' }, version: null, comment_id: 32, snippet: 'Agreed' }),
          row({ id: 7, kind: 'mention', page: { id: 13, space_key: 'eng', title: 'Ideas', slug: 'ideas' }, version: null, comment_id: 33, snippet: 'ping @bob' }),
          row({ id: 8, kind: 'mention', page: { id: 14, space_key: 'eng', title: 'Draft', slug: 'draft' }, version: 3 }),
          row({ id: 9, kind: 'assigned', page: { id: 15, space_key: 'eng', title: 'Fix login', slug: 'fix-login' }, version: null }),
          row({ id: 10, kind: 'status', page: { id: 16, space_key: 'eng', title: 'Ship it', slug: 'ship-it' }, version: null }),
        ],
      }),
    )
    render(App)
    expect(await screen.findByRole('heading', { name: 'Inbox' })).toBeTruthy()
    await screen.findByRole('link', { name: 'Runbook' })

    expect(sentence('Runbook')).toBe('Rina Putri and 2 others edited Runbook 5 times')
    expect(sentence('Alone')).toBe('Rina Putri edited Alone 3 times')
    expect(sentence('Pair')).toBe('Rina Putri and 1 other edited Pair 2 times')
    expect(sentence('Single')).toBe('Rina Putri edited Single')
    expect(sentence('Notes')).toBe('Rina Putri commented on Notes')
    expect(sentence('Plan')).toBe('Rina Putri replied to your comment on Plan')
    expect(sentence('Ideas')).toBe('Rina Putri mentioned you in a comment on Ideas')
    expect(sentence('Draft')).toBe('Rina Putri mentioned you in Draft')
    expect(sentence('Fix login')).toBe('Rina Putri assigned you Fix login')
    expect(sentence('Ship it')).toBe('Rina Putri changed the status of Ship it')

    // Snippets: "Compare vA and vB" for edits, the comment's first words for comments.
    expect(screen.getByText('Compare v12 and v17')).toBeTruthy()
    expect(screen.getByText('Compare v5 and v6')).toBeTruthy()
    expect(screen.getByText('Looks good to me')).toBeTruthy()

    // Links: version diff for edits and page mentions, the comment anchor for comments.
    const href = (title) => screen.getByRole('link', { name: title }).getAttribute('href')
    expect(href('Runbook')).toBe('/s/eng/p/7-runbook/diff?from=12&to=17')
    expect(href('Single')).toBe('/s/eng/p/10-single/diff?from=5&to=6')
    expect(href('Draft')).toBe('/s/eng/p/14-draft/diff?from=2&to=3')
    expect(href('Notes')).toBe('/s/eng/p/11-notes#comment-31')
    expect(href('Ideas')).toBe('/s/eng/p/13-ideas#comment-33')
    expect(screen.getByRole('region', { name: 'Today' })).toBeTruthy()
  })

  it('marks unread rows for screen readers and shows the key mark for an agent', async () => {
    as(() =>
      json(200, {
        next_cursor: null,
        notifications: [
          row({ id: 1, via: 'Claude Code', actor: { username: 'bob', display_name: 'Bob' } }),
          row({ id: 2, page: { id: 8, space_key: 'eng', title: 'Old', slug: 'old' }, read_at: now - 100 }),
        ],
      }),
    )
    render(App)
    await screen.findByRole('link', { name: 'Runbook' })
    expect(screen.getByRole('link', { name: 'Runbook' }).closest('p').textContent).toContain('Unread:')
    expect(screen.getByRole('link', { name: 'Old' }).closest('p').textContent).not.toContain('Unread:')
    expect(await screen.findByRole('button', { name: 'Made by Claude Code with your API key.' })).toBeTruthy()
  })

  it('opening a row marks it read and refreshes the bell', async () => {
    unreadCount = 1
    as(() => json(200, { next_cursor: null, notifications: [row({ id: 9 })] }))
    render(App)
    const link = await screen.findByRole('link', { name: 'Runbook' })
    await fireEvent.click(link)
    await waitFor(() => expect(posts).toEqual([{ ids: [9] }]))
    expect(location.pathname).toBe('/s/eng/p/7-runbook/diff')
  })

  it('Mark all read posts all, toasts the count and clears the unread look', async () => {
    unreadCount = 3
    as((url) => {
      if (url === '/api/me/notifications/read') return json(200, { count: 3 })
      return json(200, { next_cursor: null, notifications: [row({ id: 1 }), row({ id: 2, page: { id: 8, space_key: 'eng', title: 'B', slug: 'b' } })] })
    })
    render(App)
    await screen.findByRole('link', { name: 'Runbook' })
    await fireEvent.click(screen.getByRole('button', { name: 'Mark all read' }))
    expect(await screen.findByText('Marked 3 notifications read.')).toBeTruthy()
    expect(posts).toEqual([{ all: true }])
    expect(screen.getByRole('link', { name: 'Runbook' }).closest('p').textContent).not.toContain('Unread:')
  })

  it('says so when Mark all read fails and keeps the rows unread', async () => {
    unreadCount = 1
    as((url) => {
      if (url === '/api/me/notifications/read') return json(500, { code: 'x', message: 'x' })
      return json(200, { next_cursor: null, notifications: [row()] })
    })
    render(App)
    await screen.findByRole('link', { name: 'Runbook' })
    await fireEvent.click(screen.getByRole('button', { name: 'Mark all read' }))
    expect(await screen.findByText('Check your connection and try again.')).toBeTruthy()
    expect(screen.getByText('Not marked read.')).toBeTruthy()
    expect(screen.getByRole('link', { name: 'Runbook' }).closest('p').textContent).toContain('Unread:')
  })

  it('shows older notifications with the cursor, then the end line', async () => {
    as((url) => {
      if (url === '/api/me/notifications') return json(200, { next_cursor: 'n1_5_1', notifications: [row({ id: 1 })] })
      if (url === '/api/me/notifications?cursor=n1_5_1')
        return json(200, { next_cursor: null, notifications: [row({ id: 2, page: { id: 8, space_key: 'eng', title: 'Older', slug: 'older' }, created_at: now - 3 * 86400 })] })
    })
    render(App)
    await screen.findByRole('link', { name: 'Runbook' })
    expect(screen.queryByText("That's every notification.")).toBeNull()
    await fireEvent.click(screen.getByRole('button', { name: 'Show older notifications' }))
    expect(await screen.findByRole('link', { name: 'Older' })).toBeTruthy()
    expect(screen.getByText("That's every notification.")).toBeTruthy()
    expect(screen.queryByRole('button', { name: 'Show older notifications' })).toBeNull()
  })

  it('shows the empty state, and the error state with a retry', async () => {
    as(() => json(200, { next_cursor: null, notifications: [] }))
    const first = render(App)
    expect(await screen.findByText("You're all caught up")).toBeTruthy()
    expect(screen.queryByRole('button', { name: 'Mark all read' })).toBeNull()
    first.unmount()

    let fail = true
    as(() => (fail ? json(500, { code: 'x', message: 'x' }) : json(200, { next_cursor: null, notifications: [row()] })))
    render(App)
    expect(await screen.findByText("Couldn't load your notifications.")).toBeTruthy()
    fail = false
    await fireEvent.click(screen.getByRole('button', { name: 'Load notifications again' }))
    expect(await screen.findByRole('link', { name: 'Runbook' })).toBeTruthy()
  })

  it('says it is loading', async () => {
    as(() => new Promise(() => {}))
    render(App)
    expect(await screen.findByText('Loading your notifications…', {}, { timeout: 2000 })).toBeTruthy()
  })
})

describe('Home unread block', () => {
  beforeEach(() => {
    notices.unread = 0
    unreadCount = 0
    visit('/')
  })

  const homeHandler = (url) => {
    if (url === '/api/spaces') return json(200, { spaces: [{ key: 'eng', name: 'Engineering', description: '', role: 'editor' }] })
    if (url === '/api/recent') return json(200, { changes: [], next_cursor: null })
  }

  it('shows up to 5 unread rows with the count and an Open inbox link when the count is above 0', async () => {
    unreadCount = 2
    as((url) => {
      if (url === '/api/me/notifications?unread_only=true&limit=5') return json(200, { next_cursor: null, notifications: [row({ id: 1 }), row({ id: 2, kind: 'comment', version: null, comment_id: 5, page: { id: 8, space_key: 'eng', title: 'Notes', slug: 'notes' } })] })
      return homeHandler(url)
    })
    render(App)
    const block = await screen.findByRole('region', { name: /Unread for you/ })
    expect(within(block).getByRole('link', { name: 'Open inbox' }).getAttribute('href')).toBe('/inbox')
    expect(await within(block).findByRole('link', { name: 'Runbook' })).toBeTruthy()
    expect(within(block).getByText('2')).toBeTruthy()
    expect(within(block).queryByText('Compare v3 and v4')).toBeNull()
  })

  it('has no block and makes no unread request when nothing is unread', async () => {
    as(homeHandler)
    render(App)
    await screen.findByRole('heading', { name: 'Your spaces' })
    await waitFor(() => expect(globalThis.fetch).toHaveBeenCalledWith('/api/me/notifications/count', expect.anything()))
    expect(screen.queryByText('Unread for you')).toBeNull()
    expect(globalThis.fetch.mock.calls.some(([u]) => String(u).includes('unread_only'))).toBe(false)
  })

  it('keeps Home working when the unread list fails, with a Try again', async () => {
    unreadCount = 1
    let fail = true
    as((url) => {
      if (url === '/api/me/notifications?unread_only=true&limit=5')
        return fail ? json(500, { code: 'x', message: 'x' }) : json(200, { next_cursor: null, notifications: [row()] })
      return homeHandler(url)
    })
    render(App)
    expect(await screen.findByText("Couldn't load your notifications. Your spaces and recent changes still work.")).toBeTruthy()
    expect(screen.getByRole('heading', { name: 'Your spaces' })).toBeTruthy()
    fail = false
    await fireEvent.click(screen.getByRole('button', { name: 'Try again' }))
    expect(await screen.findByRole('link', { name: 'Runbook' })).toBeTruthy()
  })
})
