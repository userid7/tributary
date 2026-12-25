import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest'
import { render, screen, fireEvent, waitFor, within } from '@testing-library/svelte'
import Header from './Header.svelte'
import HeaderSearch from './HeaderSearch.svelte'
import SearchSnippet from './SearchSnippet.svelte'
import { route } from '../app/router.svelte.js'
import { session } from '../app/session.svelte.js'

const json = (status, body) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })

describe('SearchSnippet XSS safety', () => {
  it('renders <script> and <img onerror> as text with <mark> elements from ranges, never raw HTML', () => {
    const text = 'Before <script>alert(1)</script> deploy <img onerror=alert(1)> after'
    const start = text.indexOf('deploy')
    const { container } = render(SearchSnippet, {
      text,
      ranges: [{ start, end: start + 6 }],
    })

    expect(container.querySelector('script')).toBeNull()
    expect(container.querySelector('img')).toBeNull()
    const mark = container.querySelector('mark')
    expect(mark).toBeTruthy()
    expect(mark.textContent).toBe('deploy')
    expect(container.textContent).toBe(text)
  })
})

describe('HeaderSearch shortcut and lazy popover', () => {
  beforeEach(() => {
    history.replaceState(null, '', '/')
    route.path = '/'
    route.search = ''
    session.search = HeaderSearch
  })

  afterEach(() => {
    vi.useRealTimers()
  })

  it('focuses on "/" unless typing in an input, textarea, select, or contenteditable editor', async () => {
    globalThis.fetch = vi.fn(async () => json(200, { results: [], has_more: false }))
    const { container } = render(Header, {
      name: 'Alice',
      profileHref: '/profile',
      onlogout: () => {},
    })

    const searchbox = await screen.findByRole('searchbox', { name: 'Search pages and tickets' })

    // Typing "/" in body focuses searchbox.
    await fireEvent.keyDown(document.body, { key: '/' })
    expect(document.activeElement).toBe(searchbox)
    searchbox.blur()

    // Typing "/" inside an input, textarea, select, or contenteditable editor does NOT steal focus.
    const input = document.createElement('input')
    const textarea = document.createElement('textarea')
    const select = document.createElement('select')
    const editor = document.createElement('div')
    editor.setAttribute('contenteditable', 'true')
    editor.className = 'ProseMirror'
    container.append(input, textarea, select, editor)

    for (const el of [input, textarea, select, editor]) {
      el.focus()
      await fireEvent.keyDown(el, { key: '/' })
      expect(document.activeElement).toBe(el)
    }
  })

  it('debounces search, shows popover with title matches first and escaped XSS, and navigates on Enter', async () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
    const payload = {
      results: [
        {
          id: 12,
          slug: 'deploy-guide',
          title: 'Deploy <script>alert(1)</script> Guide',
          title_ranges: [{ start: 0, end: 6 }],
          space: { key: 'eng', name: 'Engineering' },
          snippet: {
            text: 'Run deploy <img onerror=alert(1)> safely',
            ranges: [{ start: 4, end: 10 }],
          },
          version: 2,
          updated_by: 'Alice',
          updated_via: null,
          updated_at: 1700000000,
        },
        {
          id: 15,
          slug: 'checklist',
          title: 'Checklist',
          title_ranges: [],
          space: { key: 'ops', name: 'Operations' },
          snippet: {
            text: 'Check deploy logs before restart',
            ranges: [{ start: 6, end: 12 }],
          },
          version: 1,
          updated_by: 'Bob',
          updated_via: null,
          updated_at: 1700000000,
        },
      ],
      has_more: true,
    }
    globalThis.fetch = vi.fn(async () => json(200, payload))

    render(Header, {
      name: 'Alice',
      profileHref: '/profile',
      onlogout: () => {},
    })

    const searchbox = await screen.findByRole('searchbox', { name: 'Search pages and tickets' })
    await fireEvent.input(searchbox, { target: { value: 'deploy' } })

    expect(globalThis.fetch).not.toHaveBeenCalled()
    await vi.advanceTimersByTimeAsync(160)
    await waitFor(() => expect(globalThis.fetch).toHaveBeenCalledTimes(1))
    expect(globalThis.fetch.mock.calls[0][0]).toBe('/api/search?q=deploy&limit=5')

    const popover = await screen.findByRole('region', { name: 'Search results' })
    expect(popover.querySelector('script')).toBeNull()
    expect(popover.querySelector('img')).toBeNull()

    const links = within(popover).getAllByRole('link')
    expect(links[0].getAttribute('href')).toBe('/s/eng/p/12-deploy-guide')
    expect(links[0].textContent).toContain('Deploy <script>alert(1)</script> Guide')
    expect(links[1].getAttribute('href')).toBe('/s/ops/p/15-checklist')
    expect(popover.textContent).toContain('Run deploy <img onerror=alert(1)> safely')
    expect(popover.querySelectorAll('mark').length).toBeGreaterThanOrEqual(2)

    // Enter navigates to /search?q=deploy and closes popover.
    await fireEvent.keyDown(searchbox, { key: 'Enter' })
    await waitFor(() => expect(location.pathname + location.search).toBe('/search?q=deploy'))
    expect(screen.queryByRole('region', { name: 'Search results' })).toBeNull()
  })

  it('shows a ticket hit with its type, key and ticket address', async () => {
    const hit = { id: 4, slug: 'gate', title: 'Gate check', title_ranges: [], space: { key: 'eng', name: 'Engineering' }, ticket: { key: 'ENG-7', number: 7, type: 'bug' } }
    globalThis.fetch = vi.fn(async () => json(200, { results: [hit], has_more: false }))
    render(Header, { name: 'Alice', profileHref: '/profile', onlogout: () => {} })
    await fireEvent.input(await screen.findByRole('searchbox', { name: 'Search pages and tickets' }), { target: { value: 'gate' } })
    const popover = await screen.findByRole('region', { name: 'Search results' })
    const link = await within(popover).findByRole('link', { name: /Gate check/ })
    expect(link.getAttribute('href')).toBe('/s/eng/t/7')
    expect(link.textContent).toContain('ENG-7')
    expect(link.querySelector('svg')).toBeTruthy()
  })

  it('shows no-match message in popover and handles errors keeping query', async () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
    let fail = false
    globalThis.fetch = vi.fn(async () =>
      fail ? json(500, { code: 'storage', message: 'boom' }) : json(200, { results: [], has_more: false }),
    )

    render(Header, {
      name: 'Alice',
      profileHref: '/profile',
      onlogout: () => {},
    })

    const searchbox = await screen.findByRole('searchbox', { name: 'Search pages and tickets' })
    await fireEvent.input(searchbox, { target: { value: 'unicorn' } })
    await vi.advanceTimersByTimeAsync(160)

    const popover = await screen.findByRole('region', { name: 'Search results' })
    expect(popover.textContent).toContain('No results for')
    expect(popover.textContent).toContain('Try fewer words')

    fail = true
    await fireEvent.input(searchbox, { target: { value: 'unicorns' } })
    await vi.advanceTimersByTimeAsync(160)
    await waitFor(() => expect(popover.textContent).toContain('Search failed. Your query is kept, try again.'))
    expect(searchbox.value).toBe('unicorns')
    expect(popover.textContent.match(/Search failed/g)).toHaveLength(1)

    // Escape clears searchbox and closes popover.
    await fireEvent.keyDown(searchbox, { key: 'Escape' })
    expect(searchbox.value).toBe('')
    expect(screen.queryByRole('region', { name: 'Search results' })).toBeNull()
  })
})
