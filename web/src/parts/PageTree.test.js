import { describe, it, expect, beforeEach, vi } from 'vitest'
import { render, screen, fireEvent, waitFor } from '@testing-library/svelte'
import { tick } from 'svelte'
import PageTree from './PageTree.svelte'
import { route } from '../app/router.svelte.js'

const samplePages = [
  { id: 1, parent_id: null, title: 'Overview', slug: 'overview', position: 0 },
  { id: 2, parent_id: null, title: 'Guides', slug: 'guides', position: 1 },
  { id: 3, parent_id: 2, title: 'Setup', slug: 'setup', position: 0 },
  { id: 4, parent_id: 3, title: 'Windows', slug: 'windows', position: 0 },
  { id: 5, parent_id: 2, title: 'Deploy', slug: 'deploy', position: 1 },
  { id: 6, parent_id: null, title: 'Changelog', slug: 'changelog', position: 2 },
]

function build1000Pages() {
  // 10 roots -> 90 depth 2 -> 300 depth 3 -> 600 depth 4 = 1000 pages.
  const pages = []
  let id = 1
  const byDepth = [[], [], [], []]
  for (const [depth, count] of [
    [0, 10],
    [1, 90],
    [2, 300],
    [3, 600],
  ]) {
    for (let i = 0; i < count; i += 1) {
      const parent_id = depth === 0 ? null : byDepth[depth - 1][i % byDepth[depth - 1].length]
      pages.push({
        id,
        parent_id,
        title: `Page ${id}`,
        slug: `page-${id}`,
        position: i,
      })
      byDepth[depth].push(id)
      id += 1
    }
  }
  return pages
}

describe('PageTree', () => {
  beforeEach(() => {
    // the sidebar header asks for the space; a 404 keeps the tests off the network
    vi.stubGlobal('fetch', vi.fn(async () => new Response('{}', { status: 404 })))
    history.replaceState(null, '', '/s/eng')
    route.path = '/s/eng'
  })

  it('marks current page with aria-current and aria-selected and opens its ancestor branches', () => {
    render(PageTree, {
      spaceKey: 'eng',
      pages: samplePages,
      currentId: 4,
      canEdit: true,
    })

    const guides = screen.getByRole('treeitem', { name: 'Guides' })
    const setup = screen.getByRole('treeitem', { name: 'Setup' })
    const windows = screen.getByRole('treeitem', { name: 'Windows' })
    const deploy = screen.getByRole('treeitem', { name: 'Deploy' })

    expect(guides.getAttribute('aria-expanded')).toBe('true')
    expect(setup.getAttribute('aria-expanded')).toBe('true')
    expect(windows.getAttribute('aria-selected')).toBe('true')
    expect(deploy.getAttribute('aria-selected')).toBe('false')
    expect(screen.getByRole('link', { name: 'Windows' }).getAttribute('aria-current')).toBe('page')
    expect(screen.getByRole('link', { name: 'Guides' }).hasAttribute('aria-current')).toBe(false)
    expect(screen.getByRole('link', { name: 'New page' }).getAttribute('href')).toBe('/s/eng/new')
  })

  it('supports chevron toggle, arrow keys, Home/End, and Enter to open the page URL', async () => {
    render(PageTree, {
      spaceKey: 'eng',
      pages: samplePages,
      canEdit: false,
    })

    const overview = screen.getByRole('treeitem', { name: 'Overview' })
    const guides = screen.getByRole('treeitem', { name: 'Guides' })
    expect(screen.queryByRole('treeitem', { name: 'Setup' })).toBeNull()

    // Chevron expands Guides
    await fireEvent.click(guides.querySelector('button.toggle'))
    await tick()
    expect(guides.getAttribute('aria-expanded')).toBe('true')
    const setup = screen.getByRole('treeitem', { name: 'Setup' })

    // Collapse back via chevron, then use keyboard
    await fireEvent.click(guides.querySelector('button.toggle'))
    await tick()
    expect(screen.queryByRole('treeitem', { name: 'Setup' })).toBeNull()

    overview.focus()
    await fireEvent.keyDown(overview, { key: 'ArrowDown' })
    await tick()
    expect(document.activeElement).toBe(guides)

    // Right expands Guides, Right moves to Setup
    await fireEvent.keyDown(guides, { key: 'ArrowRight' })
    await tick()
    expect(guides.getAttribute('aria-expanded')).toBe('true')
    await fireEvent.keyDown(guides, { key: 'ArrowRight' })
    await tick()
    expect(document.activeElement).toBe(screen.getByRole('treeitem', { name: 'Setup' }))

    // Left on collapsed Setup goes back to Guides; Left on expanded Guides collapses it
    await fireEvent.keyDown(screen.getByRole('treeitem', { name: 'Setup' }), { key: 'ArrowLeft' })
    await tick()
    expect(document.activeElement).toBe(guides)
    await fireEvent.keyDown(guides, { key: 'ArrowLeft' })
    await tick()
    expect(guides.getAttribute('aria-expanded')).toBe('false')

    // End -> Changelog, Home -> Overview, Down -> Guides, Right x2 -> Setup, Enter opens Setup
    await fireEvent.keyDown(guides, { key: 'End' })
    await tick()
    expect(document.activeElement).toBe(screen.getByRole('treeitem', { name: 'Changelog' }))
    await fireEvent.keyDown(document.activeElement, { key: 'Home' })
    await tick()
    expect(document.activeElement).toBe(overview)
    await fireEvent.keyDown(overview, { key: 'ArrowDown' })
    await tick()
    await fireEvent.keyDown(guides, { key: 'ArrowRight' })
    await tick()
    await fireEvent.keyDown(guides, { key: 'ArrowRight' })
    await tick()
    await fireEvent.keyDown(document.activeElement, { key: 'Enter' })
    await tick()
    expect(location.pathname).toBe('/s/eng/p/3-setup')
    expect(route.path).toBe('/s/eng/p/3-setup')
  })

  it('shows empty, 300ms delayed loading skeleton, and error states with DESIGN copy', async () => {
    const { unmount } = render(PageTree, {
      spaceKey: 'eng',
      pages: [],
      status: 'ready',
      canEdit: true,
    })
    expect(screen.getByText('This space has no pages yet.')).toBeTruthy()
    expect(screen.getByRole('link', { name: 'Create the first page' }).getAttribute('href')).toBe('/s/eng/new')
    unmount()

    const viewer = render(PageTree, {
      spaceKey: 'eng',
      pages: [],
      status: 'ready',
      canEdit: false,
    })
    expect(screen.getByText('This space has no pages yet.')).toBeTruthy()
    expect(screen.queryByRole('link', { name: 'Create the first page' })).toBeNull()
    viewer.unmount()

    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
    const loading = render(PageTree, {
      spaceKey: 'eng',
      pages: [],
      status: 'loading',
    })
    expect(screen.queryByText('Loading pages…')).toBeNull()
    await vi.advanceTimersByTimeAsync(300)
    expect(screen.getByText('Loading pages…')).toBeTruthy()
    vi.useRealTimers()
    loading.unmount()

    const onretry = vi.fn()
    render(PageTree, {
      spaceKey: 'eng',
      pages: [],
      status: 'error',
      onretry,
    })
    expect(
      screen.getByText("Couldn't load pages. Reload the page, or check that the server is running."),
    ).toBeTruthy()
    await fireEvent.click(screen.getByRole('button', { name: 'Try again' }))
    expect(onretry).toHaveBeenCalledTimes(1)
  })

  it('opens the drawer from the space bar, traps focus, closes on Escape with focus return, and closes on page open', async () => {
    render(PageTree, {
      spaceKey: 'eng',
      pages: samplePages,
      canEdit: true,
    })

    const trigger = screen.getByRole('button', { name: 'eng: pages and tickets' })
    trigger.focus()
    await fireEvent.click(trigger)
    await tick()

    const dialog = screen.getByRole('dialog', { name: 'Pages' })
    expect(dialog).toBeTruthy()
    await waitFor(() => expect(dialog.contains(document.activeElement)).toBe(true))

    // Focus trap: Shift+Tab from the first focusable (the space header link) wraps to the last (the foot's Recent changes link)
    const first = screen.getByRole('link', { name: /^eng Space/ })
    const last = screen.getByRole('link', { name: 'Recent changes' })
    first.focus()
    await fireEvent.keyDown(window, { key: 'Tab', shiftKey: true })
    expect(document.activeElement).toBe(last)

    // Tab from last wraps back to first focusable
    await fireEvent.keyDown(window, { key: 'Tab' })
    expect(document.activeElement).toBe(first)

    // Escape closes and returns focus to the space bar button
    await fireEvent.keyDown(window, { key: 'Escape' })
    await tick()
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(document.activeElement).toBe(trigger)

    // Reopen and open a page -> navigates and closes drawer
    await fireEvent.click(trigger)
    await tick()
    expect(screen.getByRole('dialog', { name: 'Pages' })).toBeTruthy()
    await fireEvent.click(screen.getByRole('treeitem', { name: 'Overview' }))
    await tick()
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(location.pathname).toBe('/s/eng/p/1-overview')
  })

  it('renders only expanded branches in the DOM when given 1,000 pages', () => {
    const pages = build1000Pages()
    expect(pages).toHaveLength(1000)

    // Select a depth-4 leaf (id 1000): only its 3 ancestors are expanded, all other 996 collapsed branches stay out of DOM.
    render(PageTree, {
      spaceKey: 'eng',
      pages,
      currentId: 1000,
    })

    const rendered = screen.getAllByRole('treeitem')
    expect(rendered.length).toBeLessThan(60)
    expect(screen.getByRole('treeitem', { name: 'Page 1000' }).getAttribute('aria-selected')).toBe('true')
    expect(screen.queryByRole('treeitem', { name: 'Page 500' })).toBeNull()
  })
  describe('sidebar frame', () => {
    const answer = (space) =>
      vi.stubGlobal('fetch', vi.fn(async () => new Response(JSON.stringify({ space }), { status: 200 })))

    it('shows the space header and the foot rows for a space admin, and no Tickets section', async () => {
      answer({ key: 'adm', name: 'Platform', role: 'admin' })
      render(PageTree, { spaceKey: 'adm', pages: samplePages, canEdit: true })
      expect(await screen.findByRole('link', { name: 'Platform Space · 6 pages' })).toBeTruthy()
      expect(screen.getByRole('link', { name: 'Recent changes' }).getAttribute('href')).toBe('/s/adm#recent-heading')
      expect(screen.getByRole('link', { name: 'Trash' }).getAttribute('href')).toBe('/s/adm/settings/trash')
      expect(screen.getByRole('link', { name: 'Space settings' }).getAttribute('href')).toBe('/s/adm/settings')
      expect(screen.queryByRole('link', { name: 'Tickets' })).toBeNull()
      vi.unstubAllGlobals()
    })

    it('lists the ticket views when the space has tickets on, and hides admin rows from a viewer', async () => {
      const space = { key: 'tix', name: 'Ops', role: 'viewer', tickets_enabled: true }
      const sprints = [{ id: 1, name: 'Sprint 3', state: 'closed' }, { id: 2, name: 'Sprint 4', state: 'active' }]
      vi.stubGlobal('fetch', vi.fn(async (url) => new Response(JSON.stringify(url.endsWith('/sprints') ? { sprints } : { space }), { status: 200 })))
      route.path = '/s/tix/tickets/backlog'
      render(PageTree, { spaceKey: 'tix', pages: [], canEdit: false })
      const board = await screen.findByRole('link', { name: 'Board Sprint 4' })
      expect(board.getAttribute('href')).toBe('/s/tix/tickets/board')
      expect(screen.getByRole('link', { name: 'List' }).getAttribute('href')).toBe('/s/tix/tickets')
      expect(screen.getByRole('link', { name: 'Epics' }).getAttribute('href')).toBe('/s/tix/tickets/epics')
      expect(screen.getByRole('link', { name: 'Reports' }).getAttribute('href')).toBe('/s/tix/tickets/reports')
      expect(screen.getByRole('link', { name: 'Backlog' }).getAttribute('aria-current')).toBe('page')
      expect(board.hasAttribute('aria-current')).toBe(false)
      expect(screen.queryByRole('link', { name: 'Trash' })).toBeNull()
      expect(screen.queryByRole('link', { name: 'Space settings' })).toBeNull()
      vi.unstubAllGlobals()
    })
  })
})
