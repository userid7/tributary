import { describe, it, expect } from 'vitest'
import { render, screen } from '@testing-library/svelte'
import Avatar from './Avatar.svelte'

describe('Avatar', () => {
  it('derives initials from the first letters of the first two words', () => {
    render(Avatar, { name: 'Hanan Abiyyi' })
    const avatar = screen.getByRole('img', { name: 'Hanan Abiyyi' })
    expect(avatar.textContent.trim()).toBe('HA')
    expect(avatar.getAttribute('title')).toBe('Hanan Abiyyi')
    expect(avatar.querySelector('img')).toBeNull()
  })

  it('handles single-word, multi-word, extra whitespace, and empty names', () => {
    const { rerender } = render(Avatar, { name: 'alice' })
    expect(screen.getByRole('img', { name: 'alice' }).textContent.trim()).toBe('A')

    rerender({ name: '  Rina   Putri  Lestari ' })
    expect(screen.getByRole('img', { name: 'Rina Putri Lestari' }).textContent.trim()).toBe('RP')

    rerender({ name: '   ' })
    expect(screen.getByText('?')).toBeTruthy()
  })

  it('supports size 24 and 30', () => {
    const { rerender } = render(Avatar, { name: 'Dewi Lestari', size: 24 })
    expect(screen.getByRole('img', { name: 'Dewi Lestari' }).getAttribute('data-size')).toBe('24')

    rerender({ name: 'Dewi Lestari', size: 30 })
    expect(screen.getByRole('img', { name: 'Dewi Lestari' }).getAttribute('data-size')).toBe('30')
  })
})
