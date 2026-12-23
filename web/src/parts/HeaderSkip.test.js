import { describe, it, expect, afterEach } from 'vitest'
import { render, screen, fireEvent } from '@testing-library/svelte'
import Header from './Header.svelte'
import { skip } from './HeaderMenu.svelte'
import { session } from '../app/session.svelte.js'

// Review minor 9: a "Skip to content" link, the first Tab stop, that moves focus to the screen's <main>.
describe('Skip to content', () => {
  afterEach(() => {
    session.skip = null
  })

  it('moves focus to the main element and does not navigate', async () => {
    document.body.insertAdjacentHTML('beforeend', '<main id="screen-main"><a href="/x">Inside</a></main>')
    session.skip = skip
    render(Header, { profileHref: '/profile' })
    const link = screen.getByRole('link', { name: 'Skip to content' })
    expect(await fireEvent.click(link)).toBe(false) // default prevented: the page keeps its URL
    expect(document.activeElement).toBe(document.getElementById('screen-main'))
    document.getElementById('screen-main').remove()
  })

  it('is the first link of every screen that has the header', () => {
    session.skip = skip
    const { container } = render(Header, { name: 'Rina Putri', profileHref: '/profile', onlogout: () => {} })
    const first = container.querySelector('a[href], button')
    expect(first.textContent).toBe('Skip to content')
    expect(first.getAttribute('href')).toBe('#main')
  })

  it('is not drawn until the lazy part is loaded', () => {
    const { container } = render(Header, { name: 'Rina Putri', profileHref: '/profile' })
    expect(container.textContent).not.toContain('Skip to content')
  })
})
