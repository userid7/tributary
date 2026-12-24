import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest'
import { render, screen, fireEvent, waitFor, within } from '@testing-library/svelte'
import { tick } from 'svelte'
import App from '../App.svelte'
import QuickSwitcher from './QuickSwitcher.svelte'
import { route } from '../app/router.svelte.js'
import { session } from '../app/session.svelte.js'

const json = (status, body) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })

const sampleRecent = [
  {
    id: 10,
    space_key: 'eng',
    space_name: 'Engineering',
    title: 'Deploy Staging',
    slug: 'deploy-staging',
    parent_path: ['Guides'],
  },
  {
    id: 11,
    space_key: 'ops',
    space_name: 'Operations',
    title: 'Runbook',
    slug: 'runbook',
    parent_path: [],
  },
]

describe('QuickSwitcher', () => {
  beforeEach(() => {
    history.replaceState(null, '', '/')
    route.path = '/'
    route.search = ''
    session.status = 'in'
    session.user = { username: 'alice', display_name: 'Alice', is_site_admin: false }
  })

  afterEach(() => {
    vi.useRealTimers()
  })

  it('shows recent pages before typing, moves with ArrowDown/ArrowUp, opens on Enter, and returns focus on Escape', async () => {
    globalThis.fetch = vi.fn(async (url) => {
      if (url === '/api/switch') return json(200, { pages: sampleRecent })
      return json(200, { pages: [] })
    })

    const trigger = document.createElement('button')
    trigger.textContent = 'Focus anchor'
    document.body.appendChild(trigger)
    trigger.focus()
    expect(document.activeElement).toBe(trigger)

    const host = render(QuickSwitcher, { open: true })
    const dialog = await screen.findByRole('dialog', { name: 'Quick switcher' })
    const input = within(dialog).getByRole('combobox', { name: 'Jump to a page or ticket' })
    await tick()
    expect(document.activeElement).toBe(input)

    // Recent pages load before typing with space / parent path.
    expect(await within(dialog).findByText('Recent pages')).toBeTruthy()
    expect(within(dialog).getByText('Deploy Staging')).toBeTruthy()
    expect(within(dialog).getByText('Engineering / Guides')).toBeTruthy()
    expect(within(dialog).getByText('Operations')).toBeTruthy()

    const options = within(dialog).getAllByRole('option')
    expect(options[0].getAttribute('aria-selected')).toBe('true')
    expect(options[1].getAttribute('aria-selected')).toBe('false')

    // ArrowDown moves to second item; ArrowDown wraps to first; ArrowUp wraps to second.
    await fireEvent.keyDown(input, { key: 'ArrowDown' })
    expect(options[1].getAttribute('aria-selected')).toBe('true')
    await fireEvent.keyDown(input, { key: 'ArrowDown' })
    expect(options[0].getAttribute('aria-selected')).toBe('true')
    await fireEvent.keyDown(input, { key: 'ArrowUp' })
    expect(options[1].getAttribute('aria-selected')).toBe('true')

    // Escape closes and returns focus to the previously focused element.
    await fireEvent.keyDown(window, { key: 'Escape' })
    await waitFor(() => expect(screen.queryByRole('dialog', { name: 'Quick switcher' })).toBeNull())
    expect(document.activeElement).toBe(trigger)

    // Re-open, select first with ArrowDown -> Enter opens /s/{key}/p/{id}-{slug}.
    await host.rerender({ open: true })
    const dialog2 = await screen.findByRole('dialog', { name: 'Quick switcher' })
    const input2 = within(dialog2).getByRole('combobox', { name: 'Jump to a page or ticket' })
    await within(dialog2).findByText('Deploy Staging')
    await fireEvent.keyDown(input2, { key: 'Enter' })

    await waitFor(() => expect(location.pathname).toBe('/s/eng/p/10-deploy-staging'))
    expect(screen.queryByRole('dialog', { name: 'Quick switcher' })).toBeNull()
    trigger.remove()
  })

  it('debounces typing, ignores stale responses, and navigates to /search on no-match Enter', async () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })

    let resolveSlow
    const slowPromise = new Promise((res) => {
      resolveSlow = res
    })

    globalThis.fetch = vi.fn((url) => {
      if (url === '/api/switch') {
        return Promise.resolve(json(200, { pages: sampleRecent }))
      }
      if (url === '/api/switch?q=dep') {
        return slowPromise
      }
      if (url === '/api/switch?q=deploy') {
        return Promise.resolve(
          json(200, {
            pages: [
              {
                id: 22,
                space_key: 'eng',
                space_name: 'Engineering',
                title: 'Deploy Production',
                slug: 'deploy-production',
                parent_path: [],
              },
            ],
          }),
        )
      }
      if (url === '/api/switch?q=unicorn') {
        return Promise.resolve(json(200, { pages: [] }))
      }
      return Promise.resolve(json(200, { pages: [] }))
    })

    render(QuickSwitcher, { open: true })
    const dialog = await screen.findByRole('dialog', { name: 'Quick switcher' })
    const input = within(dialog).getByRole('combobox', { name: 'Jump to a page or ticket' })
    await within(dialog).findByText('Deploy Staging')

    // First query: "dep" (slow response).
    await fireEvent.input(input, { target: { value: 'dep' } })
    expect(globalThis.fetch).toHaveBeenCalledTimes(1)
    await vi.advanceTimersByTimeAsync(90)
    await waitFor(() => expect(globalThis.fetch).toHaveBeenCalledWith('/api/switch?q=dep', expect.anything()))

    // Second query: "deploy" (fast response arrives before "dep").
    await fireEvent.input(input, { target: { value: 'deploy' } })
    await vi.advanceTimersByTimeAsync(90)
    expect(await within(dialog).findByText('Deploy Production')).toBeTruthy()

    // Now the stale "dep" response arrives and must be ignored.
    resolveSlow(
      json(200, {
        pages: [
          {
            id: 99,
            space_key: 'ops',
            space_name: 'Operations',
            title: 'Stale Result',
            slug: 'stale-result',
            parent_path: [],
          },
        ],
      }),
    )
    await tick()
    await Promise.resolve()
    expect(within(dialog).queryByText('Stale Result')).toBeNull()
    expect(within(dialog).getByText('Deploy Production')).toBeTruthy()

    // No-match query shows prompt and Enter navigates to /search?q=unicorn.
    await fireEvent.input(input, { target: { value: 'unicorn' } })
    await vi.advanceTimersByTimeAsync(90)
    await waitFor(() =>
      expect(dialog.textContent).toContain('No page titled unicorn. Press Enter to search page text.'),
    )
    await fireEvent.keyDown(input, { key: 'Enter' })
    await waitFor(() => expect(location.pathname + location.search).toBe('/search?q=unicorn'))
    expect(screen.queryByRole('dialog', { name: 'Quick switcher' })).toBeNull()
  })

  it('shows the type icon and key before a ticket title and opens the ticket screen', async () => {
    const ticket = {
      id: 12,
      space_key: 'trib',
      space_name: 'Tributary',
      title: 'Review3 agent ticket',
      slug: 'review3-agent-ticket',
      parent_path: [],
      ticket: { key: 'TRIB-80', number: 80, type: 'bug' },
    }
    globalThis.fetch = vi.fn(async () => json(200, { pages: [ticket, sampleRecent[0]] }))

    render(QuickSwitcher, { open: true })
    const dialog = await screen.findByRole('dialog', { name: 'Quick switcher' })
    const rows = await within(dialog).findAllByRole('option')
    expect(within(rows[0]).getByText('TRIB-80')).toBeTruthy()
    expect(within(rows[0]).getByRole('img', { name: 'Bug' })).toBeTruthy()
    expect(rows[0].getAttribute('href')).toBe('/s/trib/t/80')
    expect(within(rows[1]).queryByText('TRIB-80')).toBeNull()
    expect(rows[1].getAttribute('href')).toBe('/s/eng/p/10-deploy-staging')
  })

  it('shows loading and error states with retry while keeping the typed query', async () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
    let fail = true
    globalThis.fetch = vi.fn(async (url) => {
      if (url === '/api/switch') return json(200, { pages: [] })
      if (fail) return json(500, { code: 'storage', message: 'boom' })
      return json(200, { pages: sampleRecent.slice(0, 1) })
    })

    render(QuickSwitcher, { open: true })
    const dialog = await screen.findByRole('dialog', { name: 'Quick switcher' })
    const input = within(dialog).getByRole('combobox', { name: 'Jump to a page or ticket' })

    await fireEvent.input(input, { target: { value: 'deploy' } })
    await vi.advanceTimersByTimeAsync(90)
    await waitFor(() =>
      expect(dialog.textContent).toContain("Couldn't load pages. Your query is kept, try again."),
    )
    expect(input.value).toBe('deploy')

    fail = false
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Try again' }))
    expect(await within(dialog).findByText('Deploy Staging')).toBeTruthy()
  })

  it('opens on Ctrl+K and Cmd+K from App even when focus is in an input or editor, and returns focus on Escape', async () => {
    globalThis.fetch = vi.fn(async (url) => {
      if (url === '/api/me') return json(200, { user: session.user })
      if (url === '/api/spaces') return json(200, { spaces: [] })
      if (url === '/api/switch') return json(200, { pages: sampleRecent })
      return json(200, { pages: [] })
    })

    const { container } = render(App)
    await screen.findByRole('heading', { name: 'Your spaces' })
    await screen.findByText('Skip to content') // Ctrl+K comes with the header's late pieces

    // Focus an input and press Ctrl+K.
    const input = document.createElement('input')
    container.appendChild(input)
    input.focus()
    expect(document.activeElement).toBe(input)

    await fireEvent.keyDown(input, { key: 'k', ctrlKey: true })
    const dialog = await screen.findByRole('dialog', { name: 'Quick switcher' })
    expect(await within(dialog).findByText('Deploy Staging')).toBeTruthy()

    // Escape closes and returns focus to the input.
    await fireEvent.keyDown(window, { key: 'Escape' })
    await waitFor(() => expect(screen.queryByRole('dialog', { name: 'Quick switcher' })).toBeNull())
    expect(document.activeElement).toBe(input)

    // Focus a ProseMirror editor element and press Cmd+K (metaKey).
    const editor = document.createElement('div')
    editor.setAttribute('contenteditable', 'true')
    editor.className = 'ProseMirror'
    editor.tabIndex = 0
    container.appendChild(editor)
    editor.focus()
    await fireEvent.keyDown(editor, { key: 'k', metaKey: true })
    expect(await screen.findByRole('dialog', { name: 'Quick switcher' })).toBeTruthy()

    await fireEvent.keyDown(window, { key: 'Escape' })
    await waitFor(() => expect(screen.queryByRole('dialog', { name: 'Quick switcher' })).toBeNull())
    expect(document.activeElement).toBe(editor)

    input.remove()
    editor.remove()
  })
})
