import { describe, it, expect, vi, afterEach } from 'vitest'
import { render, screen, fireEvent, waitFor } from '@testing-library/svelte'
import PageActions from './PageActions.svelte'
import { narrow } from '../app/viewport.svelte.js'
import { go } from '../app/router.svelte.js'

vi.mock('../app/router.svelte.js', () => ({ go: vi.fn() }))

afterEach(() => {
  narrow.on = false
  vi.clearAllMocks()
})

const props = (over = {}) => ({
  page: { id: 7, watching: false },
  spaceKey: 'eng',
  canEdit: true,
  watchLabel: 'Watch',
  attachLabel: 'Attach file',
  onwatch: vi.fn(),
  onattach: vi.fn(),
  onfiles: vi.fn(),
  pagePath: '/s/eng/p/7-deploys',
  onmove: vi.fn(),
  ondelete: vi.fn(),
  ...over,
})

describe('PageActions', () => {
  it('shows Watch, More and Edit page on a wide screen; More holds the rest with Move to trash last', async () => {
    render(PageActions, props())
    expect(screen.getAllByRole('button').map((b) => b.textContent.trim())).toEqual(['Watch', 'More'])
    expect(screen.getByRole('link', { name: 'Edit page' })).toBeTruthy()
    expect(screen.queryByRole('link', { name: 'History' })).toBeNull()
    await fireEvent.click(screen.getByRole('button', { name: 'More' }))
    const items = await screen.findAllByRole('menuitem')
    expect(items.map((i) => i.textContent.trim())).toEqual(['History', 'Attach file', 'Move to', 'New page', 'Use as a template', 'Download Markdown', 'Print or save as PDF', 'Move to trash'])
    expect(items.at(-1).getAttribute('data-danger')).toBe('true')
  })

  it('under 800 px keeps Edit page and one More menu holding the other actions', async () => {
    narrow.on = true
    const p = props()
    render(PageActions, p)
    expect(screen.getByRole('link', { name: 'Edit page' }).getAttribute('href')).toBe('/s/eng/p/7-deploys/edit')
    expect(screen.queryByRole('button', { name: 'Move to trash' })).toBeNull()
    const more = screen.getByRole('button', { name: 'More' })
    expect(more.getAttribute('aria-expanded')).toBe('false')
    await fireEvent.click(more)
    const items = await screen.findAllByRole('menuitem')
    expect(items.map((i) => i.textContent.trim())).toEqual(['Watch', 'History', 'Attach file', 'Move to', 'New page', 'Use as a template', 'Download Markdown', 'Print or save as PDF', 'Move to trash'])
    await fireEvent.click(screen.getByRole('menuitem', { name: 'Move to' }))
    expect(p.onmove).toHaveBeenCalledTimes(1)
    await waitFor(() => expect(screen.queryByRole('menu')).toBeNull())
  })

  it('the menu items that go somewhere navigate; Move to trash is the last, destructive one', async () => {
    narrow.on = true
    const p = props()
    render(PageActions, p)
    await fireEvent.click(screen.getByRole('button', { name: 'More' }))
    await fireEvent.click(await screen.findByRole('menuitem', { name: 'History' }))
    expect(go).toHaveBeenCalledWith('/s/eng/p/7-deploys/history')
    await fireEvent.click(screen.getByRole('button', { name: 'More' }))
    await fireEvent.click(await screen.findByRole('menuitem', { name: 'New page' }))
    expect(go).toHaveBeenLastCalledWith('/s/eng/new?parent=7')
    await fireEvent.click(screen.getByRole('button', { name: 'More' }))
    const trash = await screen.findByRole('menuitem', { name: 'Move to trash' })
    expect(trash.getAttribute('data-danger')).toBe('true')
    await fireEvent.click(trash)
    expect(p.ondelete).toHaveBeenCalledTimes(1)
  })

  it('a viewer gets no Edit page and only Watch, History and the take-out actions in the menu', async () => {
    narrow.on = true
    render(PageActions, props({ canEdit: false, page: { id: 7, watching: true } }))
    expect(screen.queryByRole('link', { name: 'Edit page' })).toBeNull()
    await fireEvent.click(screen.getByRole('button', { name: 'More' }))
    const items = await screen.findAllByRole('menuitem')
    expect(items.map((i) => i.textContent.trim())).toEqual(['Stop watching', 'History', 'Download Markdown', 'Print or save as PDF'])
  })

  it('Escape closes the menu and focus returns to More', async () => {
    narrow.on = true
    render(PageActions, props())
    const more = screen.getByRole('button', { name: 'More' })
    await fireEvent.click(more)
    await screen.findByRole('menu')
    await fireEvent.keyDown(window, { key: 'Escape' })
    await waitFor(() => expect(screen.queryByRole('menu')).toBeNull())
    await waitFor(() => expect(document.activeElement).toBe(more))
  })
})
