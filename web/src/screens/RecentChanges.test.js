import { describe, it, expect, beforeEach, vi } from 'vitest'
import { render, screen, fireEvent, within } from '@testing-library/svelte'
import App from '../App.svelte'
import { route } from '../app/router.svelte.js'
import { session } from '../app/session.svelte.js'

const json = (status, body) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })
const member = { id: 2, username: 'bob', display_name: 'Bob', is_site_admin: false }

function visit(path) {
  history.replaceState(null, '', path)
  route.path = location.pathname
}

function as(user, handler) {
  session.status = 'in'
  session.user = user
  globalThis.fetch = vi.fn(async (url, init) => handler(url, init) ?? json(404, { code: 'not_found', message: 'x' }))
}

const spaces = [
  { key: 'eng', name: 'Engineering', description: '', role: 'editor' },
  { key: 'ops', name: 'Operations', description: '', role: 'viewer' },
]

const now = Math.floor(Date.now() / 1000)

const changesPage1 = [
  {
    page_id: 14,
    slug: 'deploy-guide',
    title: 'Deploy guide',
    space_key: 'eng',
    space_name: 'Engineering',
    version: 3,
    actor: 'Alice',
    via: 'Claude Code',
    at: Math.max(now - 3600, Math.floor(new Date().setHours(0, 0, 0, 0) / 1000) + 1), // an hour ago, but never before midnight
    summary: 'Add rollback steps',
  },
  {
    page_id: 9,
    slug: 'on-call',
    title: 'On call',
    space_key: 'ops',
    space_name: 'Operations',
    version: 1,
    actor: 'Bob',
    via: null,
    at: now - 86400,
    summary: '',
  },
]

const changesPage2 = [
  {
    page_id: 4,
    slug: 'architecture',
    title: 'Architecture',
    space_key: 'eng',
    space_name: 'Engineering',
    version: 2,
    actor: 'Carol',
    via: null,
    at: now - 4 * 86400,
    summary: 'Initial notes',
  },
]

describe('Home recent changes', () => {
  beforeEach(() => visit('/'))

  it('shows day-grouped changes with page link, space name, summary, ActorLine, and Show older changes', async () => {
    as(member, (url) => {
      if (url === '/api/spaces') return json(200, { spaces })
      if (url === '/api/recent') return json(200, { changes: changesPage1, next_cursor: 'r1_next' })
      if (url === '/api/recent?cursor=r1_next') return json(200, { changes: changesPage2, next_cursor: null })
    })
    render(App)

    const today = await screen.findByRole('region', { name: 'Today' })
    const link1 = within(today).getByRole('link', { name: 'Deploy guide' })
    expect(link1.getAttribute('href')).toBe('/s/eng/p/14-deploy-guide')
    expect(within(today).getByText('in Engineering')).toBeTruthy()
    expect(within(today).getByText('Add rollback steps')).toBeTruthy()
    expect(today.querySelector('.name').textContent).toBe('Edited by Alice')
    expect(
      await within(today).findByRole('button', { name: "Made by Claude Code with Alice's API key." }),
    ).toBeTruthy()
    expect(within(today).getByText(', version 3')).toBeTruthy()

    const yesterday = screen.getByRole('region', { name: 'Yesterday' })
    const link2 = within(yesterday).getByRole('link', { name: 'On call' })
    expect(link2.getAttribute('href')).toBe('/s/ops/p/9-on-call')
    expect(within(yesterday).getByText('in Operations')).toBeTruthy()
    expect(yesterday.querySelector('.name').textContent).toBe('Created by Bob')
    expect(within(yesterday).getByText('New page')).toBeTruthy()

    const showMore = screen.getByRole('button', { name: 'Show older changes' })
    await fireEvent.click(showMore)
    expect(await screen.findByRole('link', { name: 'Architecture' })).toBeTruthy()
    expect(screen.queryByRole('button', { name: 'Show older changes' })).toBeNull()
  })

  it('folds a run into one row and Show all opens it in place, keeping focus', async () => {
    const made = [1, 2, 3, 4, 5].map((n) => ({ ...changesPage1[1], page_id: n, slug: `t-${n}`, title: `Task ${n}`, at: now - n * 60 }))
    as(member, (url) => {
      if (url === '/api/spaces') return json(200, { spaces })
      if (url === '/api/recent') return json(200, { changes: made, next_cursor: null })
    })
    render(App)
    const button = await screen.findByRole('button', { name: 'Show all (5)' })
    expect(screen.getByText('created 5 pages')).toBeTruthy()
    expect(button.getAttribute('aria-expanded')).toBe('false')
    expect(screen.queryByRole('link', { name: 'Task 1' })).toBeNull()
    // The folded row names what changed (DESIGN 7.1 S16).
    expect(screen.getByText('Task 1, Task 2, Task 3 and 2 more')).toBeTruthy()

    button.focus()
    await fireEvent.click(button)
    expect(button.getAttribute('aria-expanded')).toBe('true')
    const list = document.getElementById(button.getAttribute('aria-controls'))
    expect(within(list).getAllByRole('link')).toHaveLength(5)
    // The header already says who and when: inner rows keep the title, the summary and the short time.
    expect(list.querySelector('.name')).toBeNull()
    expect(within(list).getAllByText('New page')).toHaveLength(5)
    expect(list.querySelectorAll('time')).toHaveLength(5)
    expect(document.activeElement).toBe(button)
  })

  it('shows empty state telling the user what to do first when spaces exist but no pages changed', async () => {
    as(member, (url) => {
      if (url === '/api/spaces') return json(200, { spaces })
      if (url === '/api/recent') return json(200, { changes: [], next_cursor: null })
    })
    render(App)
    expect(await screen.findByText('No changes yet')).toBeTruthy()
    expect(screen.getByText('Edits by you and your team will show up here.')).toBeTruthy()
    expect(screen.getByText('Open a space to create the first page.')).toBeTruthy()
  })

  it('shows loading after 300 ms and error with Try again when recent fails', async () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
    as(member, (url) => {
      if (url === '/api/spaces') return json(200, { spaces })
      if (url.startsWith('/api/tickets/mine')) return json(200, { tickets: [] })
      if (url === '/api/recent') return new Promise(() => {})
    })
    render(App)
    await screen.findByRole('list', { name: 'Your spaces' })
    expect(screen.queryByText('Loading recent changes…')).toBeNull()
    await vi.advanceTimersByTimeAsync(300)
    expect(screen.getByText('Loading recent changes…')).toBeTruthy()
    vi.useRealTimers()

    let recentCalls = 0
    as(member, (url) => {
      if (url === '/api/spaces') return json(200, { spaces })
      if (url.startsWith('/api/tickets/mine')) return json(200, { tickets: [] })
      if (url === '/api/recent') {
        recentCalls++
        return recentCalls === 1
          ? json(500, { code: 'storage', message: 'x' })
          : json(200, { changes: changesPage1, next_cursor: null })
      }
    })
    visit('/')
    const { unmount } = render(App)
    expect(await screen.findByText(/Couldn't load recent changes/)).toBeTruthy()
    await fireEvent.click(screen.getByRole('button', { name: 'Try again' }))
    expect(await screen.findByRole('link', { name: 'Deploy guide' })).toBeTruthy()
    unmount()
  })
})
