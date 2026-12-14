import { describe, it, expect } from 'vitest'
import { render, screen } from '@testing-library/svelte'
import AvatarStack from './AvatarStack.svelte'

describe('AvatarStack', () => {
  it('renders up to max avatars and +N for the rest', () => {
    render(AvatarStack, {
      names: ['Hanan Abiyyi', 'Rina Putri', 'Dewi Lestari', 'Budi Santoso', 'Siti Aminah'],
      max: 3,
      label: 'Watchers',
    })

    expect(screen.getByText('HA')).toBeTruthy()
    expect(screen.getByText('RP')).toBeTruthy()
    expect(screen.getByText('DL')).toBeTruthy()
    expect(screen.queryByText('BS')).toBeNull()
    expect(screen.getByText('+2')).toBeTruthy()

    const list = screen.getByRole('list', { name: 'Watchers' })
    const items = list.querySelectorAll('li')
    expect([...items].map((li) => li.textContent)).toEqual([
      'Hanan Abiyyi',
      'Rina Putri',
      'Dewi Lestari',
      'Budi Santoso',
      'Siti Aminah',
    ])
  })

  it('does not render +N when names fit within max', () => {
    render(AvatarStack, {
      names: ['Hanan Abiyyi', 'Rina Putri'],
      max: 4,
    })

    expect(screen.getByText('HA')).toBeTruthy()
    expect(screen.getByText('RP')).toBeTruthy()
    expect(screen.queryByText(/^\+/)).toBeNull()
    expect(screen.getAllByRole('listitem')).toHaveLength(2)
  })
})
