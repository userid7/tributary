import { describe, it, expect, vi, afterEach } from 'vitest'
import { render, screen, fireEvent } from '@testing-library/svelte'
import { readFileSync } from 'node:fs'
import TicketHeader from './TicketHeader.svelte'
import { stacked } from '../app/ticketNarrow.svelte.js'

afterEach(() => {
  vi.restoreAllMocks()
  delete document.documentElement.dataset.theme
  stacked.on = false
})

const props = (over = {}) => ({
  ticket: { key: 'ENG-42', type: 'bug', number: 42, parent: null },
  page: { id: 7, space_key: 'eng', title: 'Login fails', slug: 'login-fails', watching: false, watchers: { count: 0, you: false } },
  spaceKey: 'eng',
  canEdit: true,
  onwatch: vi.fn(),
  ontrash: vi.fn(),
  ...over,
})

describe('TicketHeader More menu', () => {
  it('holds History, Download Markdown (a real download of the ticket note), Print, and Move to trash last as danger', async () => {
    render(TicketHeader, props())
    await fireEvent.click(screen.getByRole('button', { name: 'More' }))
    const items = await screen.findAllByRole('menuitem')
    expect(items.map((i) => i.textContent.trim())).toEqual(['History', 'Download Markdown', 'Print or save as PDF', 'Move to trash'])
    expect(items.at(-1).dataset.danger).toBe('true')
    expect(screen.getByRole('menuitem', { name: 'History' }).getAttribute('href')).toBe('/s/eng/p/7-login-fails/history')
    const link = screen.getByRole('menuitem', { name: 'Download Markdown' })
    expect(link.getAttribute('href')).toBe('/api/spaces/eng/tickets/42/markdown')
    expect(link.hasAttribute('download')).toBe(true)
  })

  it('Print or save as PDF opens the print dialog', async () => {
    const print = (window.print = vi.fn()) // jsdom has no print
    render(TicketHeader, props())
    await fireEvent.click(screen.getByRole('button', { name: 'More' }))
    await fireEvent.click(await screen.findByRole('menuitem', { name: 'Print or save as PDF' }))
    expect(print).toHaveBeenCalledTimes(1)
    delete window.print
  })

  it('a viewer gets More too, with no Move to trash and no Edit', async () => {
    render(TicketHeader, props({ canEdit: false }))
    expect(screen.getByRole('button', { name: 'More' })).toBeTruthy()
    expect(screen.queryByRole('button', { name: 'Move to trash' })).toBeNull()
    expect(screen.queryByRole('link', { name: 'Edit' })).toBeNull()
  })

  it('under 1024 px the status leads the action row and Watch moves into More', async () => {
    stacked.on = true
    render(TicketHeader, props({ ticket: { key: 'ENG-42', type: 'bug', number: 42, parent: null, status: { id: 1, name: 'To do', category: 'todo' } } }))
    expect(screen.getByText('To do')).toBeTruthy()
    expect(screen.queryByRole('button', { name: 'Watch' })).toBeNull()
    expect(screen.getByRole('button', { name: 'Copy key ENG-42' })).toBeTruthy()
    await fireEvent.click(screen.getByRole('button', { name: 'More' }))
    expect((await screen.findAllByRole('menuitem'))[0].textContent.trim()).toBe('Watch')
  })

  it('prints in the light theme and puts the person theme back afterwards', () => {
    document.documentElement.dataset.theme = 'dark'
    render(TicketHeader, props())
    window.dispatchEvent(new Event('beforeprint'))
    expect(document.documentElement.dataset.theme).toBe('light')
    window.dispatchEvent(new Event('afterprint'))
    expect(document.documentElement.dataset.theme).toBe('dark')
  })
})

describe('Ticket print stylesheet', () => {
  it('hides every edit control and keeps the fields, text, sub-tasks, links and comments', () => {
    const css = readFileSync('src/styles/print.css', 'utf8') // vitest runs from web/
    const print = css.slice(css.indexOf('@media print'))
    for (const hook of ['.ticket-view .title-actions', '.ticket-view .composer', '.ticket-view .activity', '.ticket-view button:not(.edit):not(.trigger)', '.ticket-view .trigger > .icon', '.ticket-view .ticket > nav']) {
      expect(print).toContain(hook)
    }
    // The field buttons and the status button lose their chrome instead of vanishing, and long lines wrap.
    expect(print).toMatch(/\.ticket-view \.edit,\s*\.ticket-view \.trigger \{[^}]*border: 0 !important/)
    expect(print).toMatch(/\.ticket-view \{\s*overflow-wrap: anywhere/)
    // The screen marks its root, so the rules reach it.
    expect(readFileSync('src/screens/Ticket.svelte', 'utf8')).toContain('class="layout ticket-view"')
  })
})
