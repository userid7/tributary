import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest'
import { render, screen, fireEvent, waitFor } from '@testing-library/svelte'
import App from '../App.svelte'
import { route } from '../app/router.svelte.js'
import { session } from '../app/session.svelte.js'

const json = (status, body) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })

const user = { id: 2, username: 'bob', display_name: 'Bob', is_site_admin: false }

const spaces = [
  { key: 'eng', name: 'Engineering', description: '', role: 'editor' },
  { key: 'ops', name: 'Operations', description: '', role: 'viewer' },
]

function visit(path) {
  history.replaceState(null, '', path)
  route.path = location.pathname
  route.search = location.search
}

function as(handler) {
  session.status = 'in'
  session.user = user
  globalThis.fetch = vi.fn(
    async (url, init) =>
      (url === '/api/me' ? json(200, { user }) : handler(url, init)) ??
      json(404, { code: 'not_found', message: 'not found' }),
  )
}

describe('Search screen (/search)', () => {
  beforeEach(() => {
    visit('/search')
  })

  afterEach(() => {
    vi.useRealTimers()
  })

  it('shows initial prompt when empty, loading after 300 ms, and error state keeping query', async () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
    let attempt = 0
    visit('/search?q=deploy')
    as((url) => {
      if (url === '/api/spaces') return json(200, { spaces })
      if (String(url).startsWith('/api/search')) {
        attempt += 1
        if (attempt === 1) return new Promise(() => {})
        if (attempt === 2) return json(500, { code: 'storage', message: 'fail' })
        return json(200, { results: [], has_more: false })
      }
    })

    const first = render(App)
    await waitFor(() => expect(globalThis.fetch).toHaveBeenCalledWith('/api/search?q=deploy', expect.anything()))
    expect(screen.queryByText('Searching…')).toBeNull()
    await vi.advanceTimersByTimeAsync(300)
    expect(screen.getByText('Searching…')).toBeTruthy()
    vi.useRealTimers()
    first.unmount()

    render(App)
    expect(await screen.findByText('Search failed. Your query is kept, try again.')).toBeTruthy()
    expect(document.body.textContent.match(/Search failed/g)).toHaveLength(1)
    const input = screen.getByRole('searchbox', { name: 'Search query' })
    expect(input.value).toBe('deploy')
    await fireEvent.click(screen.getByRole('button', { name: 'Try again' }))
    expect(await screen.findByText(/No results for "deploy"\. Try fewer words\./)).toBeTruthy()
  })

  it('renders results with escaped XSS in title and body, <mark> highlights, and narrows by space filter', async () => {
    visit('/search?q=deploy')
    const xssTitle = 'Deploy <script>alert(1)</script> Guide'
    const xssSnippet = 'Run deploy <img onerror=alert(1)> now'
    as((url) => {
      if (url === '/api/spaces') return json(200, { spaces })
      if (url === '/api/search?q=deploy') {
        return json(200, {
          results: [
            {
              id: 7,
              slug: 'deploy-guide',
              title: xssTitle,
              title_ranges: [{ start: 0, end: 6 }],
              space: { key: 'eng', name: 'Engineering' },
              snippet: {
                text: xssSnippet,
                ranges: [{ start: 4, end: 10 }],
              },
              version: 3,
              updated_by: 'Alice',
              updated_via: 'Claude Code',
              updated_at: 1700000000,
            },
            {
              id: 9,
              slug: 'ops-notes',
              title: 'Ops Notes',
              title_ranges: [],
              space: { key: 'ops', name: 'Operations' },
              snippet: {
                text: 'Check deploy checklists',
                ranges: [{ start: 6, end: 12 }],
              },
              version: 1,
              updated_by: 'Bob',
              updated_via: null,
              updated_at: 1700000000,
            },
          ],
          has_more: false,
        })
      }
      if (url === '/api/search?q=deploy&space=eng') {
        return json(200, { results: [], has_more: false })
      }
    })

    const { container } = render(App)
    const link = await screen.findByRole('link', { name: xssTitle })
    expect(link.getAttribute('href')).toBe('/s/eng/p/7-deploy-guide')
    expect(container.querySelector('script')).toBeNull()
    expect(container.querySelector('img')).toBeNull()
    expect(screen.getByText('2 results.')).toBeTruthy()
    expect([...document.querySelectorAll('.name')].map((n) => n.textContent)).toContain('Edited by Alice')
    expect(
      await screen.findByRole('button', { name: "Made by Claude Code with Alice's API key." }),
    ).toBeTruthy()

    const marks = container.querySelectorAll('mark')
    expect(marks.length).toBeGreaterThanOrEqual(2)
    expect(marks[0].textContent).toBe('Deploy')
    expect(marks[1].textContent).toBe('deploy')
    expect(container.textContent).toContain(xssSnippet)

    // Narrow with space filter -> shows space-aware no-match message and "Search all spaces" button.
    const select = screen.getByLabelText('Space')
    await fireEvent.change(select, { target: { value: 'eng' } })
    expect(await screen.findByText('No results for "deploy". Try fewer words, or search all spaces.')).toBeTruthy()

    await fireEvent.click(screen.getByRole('button', { name: 'Search all spaces' }))
    expect(await screen.findByText('2 results.')).toBeTruthy()
  })

  it('updates results as you type on the /search page', async () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
    as((url) => {
      if (url === '/api/spaces') return json(200, { spaces })
      if (url === '/api/search?q=runbook') {
        return json(200, {
          results: [
            {
              id: 3,
              slug: 'runbook',
              title: 'Runbook',
              title_ranges: [{ start: 0, end: 7 }],
              space: { key: 'eng', name: 'Engineering' },
              snippet: { text: 'Steps', ranges: [] },
              version: 1,
              updated_by: 'Alice',
              updated_via: null,
              updated_at: 1700000000,
            },
          ],
          has_more: false,
        })
      }
    })

    render(App)
    const input = await screen.findByRole('searchbox', { name: 'Search query' })
    // Results update as you type, so there is no Search button; the phone keyboard says "search" (DESIGN 7.1 P14).
    expect(screen.queryByRole('button', { name: 'Search' })).toBeNull()
    expect(input.getAttribute('enterkeyhint')).toBe('search')
    await fireEvent.input(input, { target: { value: 'runbook' } })
    await vi.advanceTimersByTimeAsync(160)

    expect(await screen.findByRole('link', { name: 'Runbook' })).toBeTruthy()
  })

  const hit = {
    id: 7,
    slug: 'deploy-guide',
    title: 'Deployment guide',
    title_ranges: [],
    space: { key: 'eng', name: 'Engineering' },
    snippet: { text: 'Roll back', ranges: [] },
    version: 1,
    updated_by: 'Alice',
    updated_via: null,
    updated_at: 1700000000,
  }

  it('keeps the words typed, shows the empty state and a link to the suggested spelling', async () => {
    visit('/search?q=deploymnet')
    as((url) => {
      if (url === '/api/spaces') return json(200, { spaces })
      if (url === '/api/search?q=deploymnet') {
        return json(200, { results: [], has_more: false, suggestion: 'deployment', partial: false })
      }
      if (url === '/api/search?q=deployment') {
        return json(200, { results: [hit], has_more: false, suggestion: null, partial: false })
      }
    })
    render(App)
    expect(await screen.findByText(/No results for "deploymnet"/)).toBeTruthy()
    expect(screen.queryByText(/Showing results for/)).toBeNull()
    const link = screen.getByRole('link', { name: 'Search for deployment instead?' })
    expect(link.getAttribute('href')).toBe('/search?q=deployment')
    await fireEvent.click(link)
    expect(await screen.findByText(hit.title)).toBeTruthy()
    expect(screen.queryByRole('link', { name: /Search for .* instead/ })).toBeNull()
  })

  it('shows no suggestion line when results exist or the server sent none', async () => {
    visit('/search?q=please')
    as((url) => {
      if (url === '/api/spaces') return json(200, { spaces })
      if (String(url).startsWith('/api/search')) {
        return json(200, { results: [hit], has_more: false, suggestion: null, partial: false })
      }
    })
    render(App)
    expect(await screen.findByText(hit.title)).toBeTruthy()
    expect(screen.queryByRole('link', { name: /instead/ })).toBeNull()
  })

  it('shows one line when the results are pages with most of the words', async () => {
    visit('/search?q=what+is+rollback+unicorn')
    as((url) => {
      if (url === '/api/spaces') return json(200, { spaces })
      if (String(url).startsWith('/api/search')) {
        return json(200, { results: [hit], has_more: false, suggestion: null, partial: true })
      }
    })
    render(App)
    expect(
      await screen.findByText('No result has all these words. Showing the results with most of them.'),
    ).toBeTruthy()
  })

  it('offers no Space select when you can see only one space', async () => {
    visit('/search?q=roll')
    as((url) => {
      if (url === '/api/spaces') return json(200, { spaces: [spaces[0]] })
      if (String(url).startsWith('/api/search')) return json(200, { results: [hit], has_more: false })
    })
    render(App)
    expect(await screen.findByText(hit.title)).toBeTruthy()
    expect(screen.queryByLabelText('Space')).toBeNull()
  })

})
