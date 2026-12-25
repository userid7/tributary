import { describe, it, expect, vi, afterEach } from 'vitest'
import { render, screen, fireEvent, waitFor, within } from '@testing-library/svelte'
import { tick } from 'svelte'
import Header from './Header.svelte'
import HeaderMenu, { narrow } from './HeaderMenu.svelte'
import { notices } from '../app/notifications.svelte.js'
import { session } from '../app/session.svelte.js'
import { setTheme } from '../app/theme.svelte.js'

describe('Header', () => {
  it('shows the wordmark as a link home named "Tributary, home" when signed in', () => {
    render(Header, { name: 'Rina Putri', profileHref: '/profile' })
    const logo = screen.getByRole('link', { name: 'Tributary, home' })
    expect(logo.getAttribute('href')).toBe('/')
    expect(logo.textContent).toBe('Tributary')
  })

  it('shows the wordmark as plain text on the bar of the sign-in screens', () => {
    render(Header, {})
    expect(screen.queryByRole('link', { name: 'Tributary, home' })).toBeNull()
    expect(screen.getByText('Tributary')).toBeTruthy()
  })

  it('wide and signed in: one account button holds Profile, Administration, theme and Log out, with no Inbox row', async () => {
    session.menu = HeaderMenu
    session.status = 'in'
    session.user = { display_name: 'Rina Putri', is_site_admin: true }
    narrow.on = false
    render(Header, { profileHref: '/profile' })
    expect(screen.queryByRole('button', { name: 'Log out' })).toBeNull()
    expect(screen.queryByRole('button', { name: /^Menu/ })).toBeNull()
    const toggle = screen.getByRole('button', { name: 'Account menu, Rina Putri' })
    expect(toggle.getAttribute('aria-expanded')).toBe('false')
    await fireEvent.click(toggle)
    const panel = within(document.getElementById(toggle.getAttribute('aria-controls')))
    await waitFor(() => expect(document.activeElement).toBe(panel.getByRole('link', { name: /^Profile/ })))
    expect(panel.getByRole('link', { name: 'Administration' }).getAttribute('href')).toBe('/admin/users')
    expect(panel.getByRole('button', { name: /^Switch to/ })).toBeTruthy()
    expect(panel.getByRole('button', { name: 'Log out' })).toBeTruthy()
    expect(panel.queryByRole('link', { name: 'Inbox' })).toBeNull()
    await fireEvent.keyDown(document.activeElement, { key: 'Escape' })
    await tick()
    expect(toggle.getAttribute('aria-expanded')).toBe('false')
    expect(document.activeElement).toBe(toggle)
    session.menu = null
    session.user = null
  })

  it('marks the row for the stylesheet to hide under 800 px only once the Menu is loaded', () => {
    const props = { name: 'Rina Putri', profileHref: '/profile', onlogout: () => {} }
    session.menu = null
    const before = render(Header, props)
    expect(before.container.querySelector('.who').hasAttribute('data-menu')).toBe(false)
    before.unmount()
    session.menu = HeaderMenu
    const after = render(Header, props)
    expect(after.container.querySelector('.who').hasAttribute('data-menu')).toBe(true)
    session.menu = null
  })
})

// Review M6: under 800 px the right side is one Menu button, so the bar never overflows.
describe('Header Menu on a narrow screen', () => {
  afterEach(() => {
    narrow.on = false
    notices.unread = 0
    session.menu = null
    session.user = null
    setTheme('light')
    localStorage.clear()
  })

  // The screens pass the same person, theme and log out to Header that the Menu reads from the stores.
  const mount = (unread = 0, status = 'in') => {
    narrow.on = true
    notices.unread = unread
    session.menu = HeaderMenu
    session.status = status
    session.user = status === 'in' ? { display_name: 'Rina Putri', is_site_admin: true } : null
    globalThis.fetch = vi.fn(async () => new Response('{}', { status: 200 }))
    render(Header, { name: 'Rina Putri', profileHref: '/profile', ontheme: () => {}, onlogout: () => {} })
    return screen.getByRole('button', { name: /^Menu/ })
  }
  const panelOf = (toggle) => within(document.getElementById(toggle.getAttribute('aria-controls')))

  it('shows one Menu button, closed, with aria-expanded false', () => {
    const toggle = mount()
    expect(toggle.getAttribute('aria-expanded')).toBe('false')
    expect(toggle.textContent).toContain('Menu')
    expect(document.getElementById(toggle.getAttribute('aria-controls'))).toBeNull()
  })

  it('opens on click: focus goes to the first row and every row is there', async () => {
    const toggle = mount()
    await fireEvent.click(toggle)
    await waitFor(() => expect(toggle.getAttribute('aria-expanded')).toBe('true'))
    const panel = panelOf(toggle)
    await waitFor(() => expect(document.activeElement).toBe(panel.getByRole('link', { name: 'Inbox' })))
    expect(panel.getByRole('link', { name: /^Profile/ }).getAttribute('href')).toBe('/profile')
    expect(panel.getByRole('link', { name: 'Administration' }).getAttribute('href')).toBe('/admin/users')
    expect(panel.getByRole('button', { name: 'Switch to dark theme' })).toBeTruthy()
    expect(panel.getByRole('button', { name: 'Log out' })).toBeTruthy()
  })

  it('closes on Escape and gives focus back to the Menu button', async () => {
    const toggle = mount()
    await fireEvent.click(toggle)
    await waitFor(() => expect(document.getElementById(toggle.getAttribute('aria-controls'))).toBeTruthy())
    await fireEvent.keyDown(document.activeElement, { key: 'Escape' })
    await tick()
    expect(toggle.getAttribute('aria-expanded')).toBe('false')
    expect(document.getElementById(toggle.getAttribute('aria-controls'))).toBeNull()
    expect(document.activeElement).toBe(toggle)
  })

  it('closes on a click outside, and when Tab leaves the menu', async () => {
    const toggle = mount()
    await fireEvent.click(toggle)
    await waitFor(() => expect(toggle.getAttribute('aria-expanded')).toBe('true'))
    await fireEvent.click(document.body)
    await tick()
    expect(toggle.getAttribute('aria-expanded')).toBe('false')

    await fireEvent.click(toggle)
    await waitFor(() => expect(toggle.getAttribute('aria-expanded')).toBe('true'))
    const outside = document.createElement('button')
    document.body.append(outside)
    await fireEvent.focusOut(panelOf(toggle).getByRole('button', { name: 'Log out' }), { relatedTarget: outside })
    await tick()
    expect(toggle.getAttribute('aria-expanded')).toBe('false')
    outside.remove()
  })

  it('switches the theme and logs out from the menu, closing it each time', async () => {
    const toggle = mount()
    await fireEvent.click(toggle)
    await waitFor(() => expect(toggle.getAttribute('aria-expanded')).toBe('true'))
    await fireEvent.click(panelOf(toggle).getByRole('button', { name: 'Switch to dark theme' }))
    expect(document.documentElement.getAttribute('data-theme')).toBe('dark')
    await tick()
    expect(toggle.getAttribute('aria-expanded')).toBe('false')
    await fireEvent.click(toggle)
    await waitFor(() => expect(toggle.getAttribute('aria-expanded')).toBe('true'))
    expect(panelOf(toggle).getByRole('button', { name: 'Switch to light theme' })).toBeTruthy()
    await fireEvent.click(panelOf(toggle).getByRole('button', { name: 'Log out' }))
    expect(globalThis.fetch).toHaveBeenCalledWith('/api/logout', expect.objectContaining({ method: 'POST' }))
  })

  it('keeps the unread count on the Menu button, in its name and as a badge, and on the Inbox row', async () => {
    const toggle = mount(3)
    expect(toggle.getAttribute('aria-label')).toBe('Menu, 3 unread')
    expect(toggle.textContent).toContain('3')
    await fireEvent.click(toggle)
    await waitFor(() => expect(toggle.getAttribute('aria-expanded')).toBe('true'))
    expect(panelOf(toggle).getByRole('link', { name: /^Inbox/ }).textContent).toContain('3 unread')
  })

  it('on the forced password change it holds only theme and Log out', async () => {
    const toggle = mount(0, 'must_change')
    await fireEvent.click(toggle)
    await waitFor(() => expect(toggle.getAttribute('aria-expanded')).toBe('true'))
    const panel = panelOf(toggle)
    expect(panel.getByRole('button', { name: 'Log out' })).toBeTruthy()
    expect(panel.queryByRole('link', { name: 'Inbox' })).toBeNull()
    expect(panel.queryByRole('link', { name: /^Profile/ })).toBeNull()
  })
})
