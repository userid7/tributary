import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { render, screen, fireEvent, waitFor } from '@testing-library/svelte'
import BellLink from './BellLink.svelte'
import HeaderBell from './HeaderBell.svelte'
import { notices } from '../app/notifications.svelte.js'
import { route } from '../app/router.svelte.js'

describe('BellLink', () => {
  it('links to the inbox with a label that says the count', () => {
    render(BellLink, { count: 3 })
    const link = screen.getByRole('link', { name: 'Inbox, 3 unread' })
    expect(link.getAttribute('href')).toBe('/inbox')
    expect(link.getAttribute('title')).toBe('Inbox, 3 unread')
    expect(link.textContent.trim()).toBe('3')
  })

  it('shows no badge at 0, caps at 99+ and marks the inbox as current', () => {
    const first = render(BellLink, { count: 0 })
    expect(screen.getByRole('link', { name: 'Inbox, nothing unread' }).textContent.trim()).toBe('')
    first.unmount()
    render(BellLink, { count: 120, current: true })
    const link = screen.getByRole('link', { name: 'Inbox, 120 unread' })
    expect(link.textContent.trim()).toBe('99+')
    expect(link.getAttribute('aria-current')).toBe('page')
  })
})

describe('HeaderBell and the unread store', () => {
  let counts
  beforeEach(() => {
    notices.unread = 0
    counts = 0
    route.path = '/'
    globalThis.fetch = vi.fn(async (url) => {
      if (url === '/api/me/notifications/count') {
        counts += 1
        return new Response(JSON.stringify({ unread: counts }), { status: 200 })
      }
      return new Response('{}', { status: 404 })
    })
  })
  afterEach(() => vi.useRealTimers())

  it('reads the count when it mounts and shows it', async () => {
    render(HeaderBell)
    expect(await screen.findByRole('link', { name: 'Inbox, 1 unread' })).toBeTruthy()
  })

  it('reads again on a route change, on focus and when the tab becomes visible, not when hidden', async () => {
    render(HeaderBell)
    await waitFor(() => expect(counts).toBe(1))

    route.path = '/s/eng'
    await waitFor(() => expect(counts).toBe(2))

    await fireEvent(window, new Event('focus'))
    await waitFor(() => expect(counts).toBe(3))

    Object.defineProperty(document, 'visibilityState', { value: 'hidden', configurable: true })
    await fireEvent(document, new Event('visibilitychange'))
    expect(counts).toBe(3)
    Object.defineProperty(document, 'visibilityState', { value: 'visible', configurable: true })
    await fireEvent(document, new Event('visibilitychange'))
    await waitFor(() => expect(counts).toBe(4))
  })

  it('never polls: ten minutes pass and nothing is fetched', async () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'setInterval'] })
    render(HeaderBell)
    await vi.waitFor(() => expect(counts).toBe(1))
    await vi.advanceTimersByTimeAsync(10 * 60 * 1000)
    expect(counts).toBe(1)
    expect(vi.getTimerCount()).toBe(0)
  })

  it('stops listening when it goes away', async () => {
    const view = render(HeaderBell)
    await waitFor(() => expect(counts).toBe(1))
    view.unmount()
    await fireEvent(window, new Event('focus'))
    expect(counts).toBe(1)
  })
})
