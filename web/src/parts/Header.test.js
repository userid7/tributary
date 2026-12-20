import { describe, it, expect } from 'vitest'
import { render, screen } from '@testing-library/svelte'
import Header from './Header.svelte'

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
})
