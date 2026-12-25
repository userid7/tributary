import { describe, it, expect, beforeEach, vi } from 'vitest'
import { render, screen, fireEvent, waitFor, within } from '@testing-library/svelte'
import App from '../App.svelte'
import { route } from '../app/router.svelte.js'
import { session } from '../app/session.svelte.js'
import { clearTreeCache } from '../app/spaceTree.svelte.js'

const json = (status, body) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })
const user = { id: 2, username: 'bob', display_name: 'Bob', is_site_admin: false }

function visit(path) {
  const url = new URL(path, 'http://localhost')
  history.replaceState(null, '', url.pathname + url.search)
  route.path = url.pathname
}

function as(handler) {
  session.status = 'in'
  session.user = user
  globalThis.fetch = vi.fn(
    async (url, init) =>
      (url === '/api/me' ? json(200, { user }) : handler(url, init)) ??
      json(404, { code: 'not_found', message: 'x' }),
  )
}

const now = Math.floor(Date.now() / 1000)

const page = (over = {}) => ({
  id: 7,
  space_key: 'eng',
  parent_id: 3,
  title: 'Deploys',
  slug: 'deploys',
  version: 4,
  markdown: 'Hello',
  html: '<p>Hello world</p>',
  role: 'viewer',
  breadcrumbs: [{ id: 3, title: 'Runbooks', slug: 'runbooks' }],
  updated_by: 'Alice',
  updated_via: null,
  updated_at: now - 3600,
  ...over,
})

const versionsList = [
  { version: 4, title: 'Deploys', author: 'Bob', via: 'Claude Code', summary: 'Agent tweak', created_at: now - 1800 },
  { version: 3, title: 'Deploys', author: 'Alice', via: null, summary: 'Added rollback', created_at: now - 3600 },
  { version: 2, title: 'Deploys', author: 'Alice', via: null, summary: '', created_at: now - 7200 },
]

const sampleDiff = (from = 2, to = 4) => ({
  from: from
    ? { version: from, title: 'Deploys', author: 'Alice', via: null, summary: '', created_at: now - 7200 }
    : null,
  to: { version: to, title: 'Deploys', author: 'Bob', via: 'Claude Code', summary: 'Agent tweak', created_at: now - 1800 },
  diff: {
    inline: [
      { op: 'equal', text: 'Run ' },
      { op: 'delete', text: 'old' },
      { op: 'insert', text: 'new <script>' },
    ],
    lines: [
      { op: 'delete', text: 'Run old', old_no: 1, new_no: null },
      { op: 'insert', text: 'Run new <script>', old_no: null, new_no: 1 },
    ],
  },
})

describe('Page view History action', () => {
  beforeEach(() => {
    clearTreeCache()
    visit('/s/eng/p/7-deploys')
  })

  it('offers History in the More menu to viewers and editors alike', async () => {
    as((url) => url === '/api/spaces/eng/pages/7' && json(200, { page: page({ role: 'viewer' }) }))
    render(App)
    await fireEvent.click(await screen.findByRole('button', { name: 'More' }))
    await fireEvent.click(await screen.findByRole('menuitem', { name: 'History' }))
    await waitFor(() => expect(location.pathname).toBe('/s/eng/p/7-deploys/history'))
  })
})

describe('History screen', () => {
  beforeEach(() => {
    clearTreeCache()
    visit('/s/eng/p/7-deploys/history')
  })

  it('shows versions with author, via tag, summary, stream-line branch marker, and version link', async () => {
    as((url) => {
      if (url === '/api/spaces/eng/pages/7') return json(200, { page: page() })
      if (url === '/api/spaces/eng/pages/7/versions') {
        return json(200, { versions: versionsList, next_cursor: 'v1_00000002' })
      }
    })
    render(App)
    expect(await screen.findByRole('heading', { name: 'Deploys: History' })).toBeTruthy()
    expect(await screen.findByText('Added rollback')).toBeTruthy()
    const agentMarker = await screen.findByRole('button', { name: 'Made by Claude Code with your API key.' })
    expect(agentMarker).toBeTruthy()
    const agentRow = agentMarker.closest('li')
    expect(agentRow.getAttribute('data-agent')).toBe('true')
    const humanRow = screen.getByText('Added rollback').closest('li')
    expect(humanRow.getAttribute('data-agent')).toBeNull()

    const v3Link = screen.getByRole('link', { name: 'v3' })
    expect(v3Link.getAttribute('href')).toBe('/s/eng/p/7-deploys/diff?to=3')
  })

  it('enforces the third-tick rule and enables Compare vA and vB when two are ticked', async () => {
    as((url) => {
      if (url === '/api/spaces/eng/pages/7') return json(200, { page: page() })
      if (url === '/api/spaces/eng/pages/7/versions') {
        return json(200, { versions: versionsList, next_cursor: null })
      }
    })
    render(App)
    const c4 = await screen.findByRole('checkbox', { name: 'Select v4 to compare' })
    const c3 = screen.getByRole('checkbox', { name: 'Select v3 to compare' })
    const c2 = screen.getByRole('checkbox', { name: 'Select v2 to compare' })

    expect(screen.getByRole('button', { name: 'Compare two versions' }).disabled).toBe(true)

    expect(screen.queryByRole('link', { name: 'Back to page' })).toBeNull()
    expect(screen.getByRole('button', { name: 'Compare two versions' }).getAttribute('data-variant')).toBe('secondary')

    await fireEvent.click(c4)
    expect(c4.checked).toBe(true)
    expect(screen.getByRole('button', { name: 'Compare two versions' }).disabled).toBe(true)

    await fireEvent.click(c2)
    let compareLink = screen.getByRole('link', { name: 'Compare v2 and v4' })
    expect(compareLink.getAttribute('href')).toBe('/s/eng/p/7-deploys/diff?from=2&to=4')
    expect(compareLink.getAttribute('data-variant')).toBe('primary')

    // Third tick drops the oldest (v4), keeping v2 and v3.
    await fireEvent.click(c3)
    expect(c4.checked).toBe(false)
    expect(c2.checked).toBe(true)
    expect(c3.checked).toBe(true)
    compareLink = screen.getByRole('link', { name: 'Compare v2 and v3' })
    expect(compareLink.getAttribute('href')).toBe('/s/eng/p/7-deploys/diff?from=2&to=3')

    // Keyboard: Space toggles checkbox via change event and unticking disables compare.
    c2.focus()
    expect(document.activeElement).toBe(c2)
    await fireEvent.click(c2)
    expect(c2.checked).toBe(false)
    expect(screen.getByRole('button', { name: 'Compare two versions' }).disabled).toBe(true)
  })

  it('loads older versions with Show older versions cursor button', async () => {
    as((url) => {
      if (url === '/api/spaces/eng/pages/7') return json(200, { page: page() })
      if (url === '/api/spaces/eng/pages/7/versions') {
        return json(200, { versions: versionsList, next_cursor: 'v1_00000002' })
      }
      if (url === '/api/spaces/eng/pages/7/versions?cursor=v1_00000002') {
        return json(200, {
          versions: [{ version: 1, title: 'Deploys', author: 'Alice', via: null, summary: 'First', created_at: now - 9000 }],
          next_cursor: null,
        })
      }
    })
    render(App)
    const more = await screen.findByRole('button', { name: 'Show older versions' })
    await fireEvent.click(more)
    expect(await screen.findByText('First')).toBeTruthy()
    expect([...document.querySelectorAll('.name')].map((n) => n.textContent)).toContain('Created by Alice')
    expect(screen.queryByRole('button', { name: 'Show older versions' })).toBeNull()
  })

  it('a ticket history breadcrumb is space, Tickets, key, History', async () => {
    as((url) => {
      if (url === '/api/spaces/eng/pages/7') return json(200, { page: page({ kind: 'ticket' }), ticket: { key: 'ENG-42', number: 42 } })
      if (url === '/api/spaces/eng/pages/7/versions') return json(200, { versions: versionsList, next_cursor: null })
    })
    visit('/s/eng/p/7-deploys/history')
    render(App)
    const nav = await screen.findByRole('navigation', { name: 'Breadcrumbs' })
    expect([...nav.querySelectorAll('li')].slice(1).map((li) => li.textContent.trim())).toEqual(['Tickets', 'ENG-42', 'History'])
    expect(within(nav).getByRole('link', { name: 'ENG-42' }).getAttribute('href')).toBe('/s/eng/t/42')
    expect(within(nav).getByRole('link', { name: 'Tickets' }).getAttribute('href')).toBe('/s/eng/tickets')
  })

  it('shows the single-version empty state when only v1 exists', async () => {
    as((url) => {
      if (url === '/api/spaces/eng/pages/7') return json(200, { page: page({ version: 1 }) })
      if (url === '/api/spaces/eng/pages/7/versions') {
        return json(200, {
          versions: [{ version: 1, title: 'Deploys', author: 'Alice', via: null, summary: '', created_at: now - 100 }],
          next_cursor: null,
        })
      }
    })
    render(App)
    expect(await screen.findByText('This page has one version so far, v1.')).toBeTruthy()
  })

  it('corrects a stale slug and shows not-found on 404', async () => {
    visit('/s/eng/p/7-old-slug/history')
    as((url) => {
      if (url === '/api/spaces/eng/pages/7') return json(200, { page: page() })
      if (url === '/api/spaces/eng/pages/7/versions') {
        return json(200, { versions: versionsList, next_cursor: null })
      }
    })
    const { unmount } = render(App)
    await screen.findByRole('heading', { name: 'Deploys: History' })
    await waitFor(() => expect(location.pathname).toBe('/s/eng/p/7-deploys/history'))
    unmount()

    visit('/s/eng/p/7-deploys/history')
    as(() => json(404, { code: 'not_found', message: 'missing' }))
    render(App)
    expect(await screen.findByText(/doesn't exist, or you don't have access/)).toBeTruthy()
  })

  it('shows loading after 300 ms and error state with Try again', async () => {
    vi.useFakeTimers()
    try {
      let resolveVersions
      as((url) => {
        if (url === '/api/spaces/eng/pages/7') return json(200, { page: page() })
        if (url === '/api/spaces/eng/pages/7/versions') {
          return new Promise((r) => {
            resolveVersions = () => r(json(500, { code: 'storage', message: 'fail' }))
          })
        }
      })
      render(App)
      await vi.advanceTimersByTimeAsync(350)
      expect(screen.getByText('Loading versions…')).toBeTruthy()
      resolveVersions()
      vi.useRealTimers()
      expect(await screen.findByRole('button', { name: 'Try again' })).toBeTruthy()
    } finally {
      vi.useRealTimers()
    }
  })
})

describe('Diff screen', () => {
  beforeEach(() => {
    clearTreeCache()
    visit('/s/eng/p/7-deploys/diff?from=2&to=4')
  })

  it('shows From and To version pickers with actor lines and switches between rendered and raw Markdown', async () => {
    as((url) => {
      if (url === '/api/spaces/eng/pages/7') return json(200, { page: page() })
      if (url === '/api/spaces/eng/pages/7/diff?from=2&to=4') {
        return json(200, sampleDiff(2, 4))
      }
      if (url === '/api/spaces/eng/pages/7/diff?from=1&to=4') {
        return json(200, sampleDiff(1, 4))
      }
    })
    render(App)
    expect(await screen.findByRole('heading', { name: 'Deploys: Compare versions' })).toBeTruthy()

    const crumbs = screen.getByRole('navigation', { name: 'Breadcrumbs' })
    expect(within(crumbs).getByRole('link', { name: 'History' }).getAttribute('href')).toBe('/s/eng/p/7-deploys/history')
    expect(screen.queryByRole('link', { name: 'Back to history' })).toBeNull()

    const fromSelect = await screen.findByLabelText('From')
    const toSelect = screen.getByLabelText('To')
    expect(fromSelect.value).toBe('2')
    expect(toSelect.value).toBe('4')

    expect(screen.getByText('Edited by Alice')).toBeTruthy()
    expect(screen.getByText('Edited by Bob')).toBeTruthy()
    expect(
      await screen.findByRole('button', { name: 'Made by Claude Code with your API key.' }),
    ).toBeTruthy()

    // Words mode by default, markup stays text, screen-reader prefixes present.
    const del = document.querySelector('del')
    const ins = document.querySelector('ins')
    expect(del.textContent).toBe('old')
    expect(del.getAttribute('aria-label')).toBe('Removed: old')
    expect(ins.textContent).toBe('new <script>')
    expect(ins.getAttribute('aria-label')).toBe('Added: new <script>')
    expect(document.querySelector('ins script')).toBeNull()

    // Switch to Lines via keyboard ArrowRight on the radio group.
    const renderedRadio = screen.getByRole('radio', { name: 'Words' })
    renderedRadio.focus()
    await fireEvent.keyDown(renderedRadio, { key: 'ArrowRight' })
    const rawRadio = screen.getByRole('radio', { name: 'Lines' })
    expect(rawRadio.getAttribute('aria-checked')).toBe('true')
    const lines = [...document.querySelectorAll('.raw .line')]
    expect(lines.map((l) => l.querySelector('.sr-only').textContent)).toEqual(['Removed:', 'Added:'])

    // Changing From picker loads the new diff and updates the URL.
    await fireEvent.change(fromSelect, { target: { value: '1' } })
    await waitFor(() => expect(location.search).toBe('?from=1&to=4'))
    expect(await screen.findByText('Created by Alice')).toBeTruthy()
  })

  it('supports viewing v1 initial change when from is omitted', async () => {
    visit('/s/eng/p/7-deploys/diff?to=1')
    as((url) => {
      if (url === '/api/spaces/eng/pages/7') return json(200, { page: page({ version: 2 }) })
      if (url === '/api/spaces/eng/pages/7/diff?to=1') {
        return json(200, sampleDiff(null, 1))
      }
    })
    render(App)
    expect(await screen.findByText('Initial version (nothing before v1)')).toBeTruthy()
    expect(screen.getByLabelText('From').value).toBe('0')
    expect(screen.getByLabelText('To').value).toBe('1')
  })

  it('shows error state when diff fails to load', async () => {
    as((url) => {
      if (url === '/api/spaces/eng/pages/7') return json(200, { page: page() })
      if (url === '/api/spaces/eng/pages/7/diff?from=2&to=4') return json(500, { code: 'storage', message: 'fail' })
    })
    render(App)
    expect(await screen.findByRole('button', { name: 'Try again' })).toBeTruthy()
  })
})
