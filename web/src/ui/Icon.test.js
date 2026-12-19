import { describe, it, expect, vi } from 'vitest'
import { render } from '@testing-library/svelte'
import Icon from './Icon.svelte'

const NAMES = [
  'search',
  'bell',
  'eye',
  'eye-off',
  'comment',
  'paperclip',
  'clock',
  'chevron',
  'plus',
  'pencil',
  'trash',
  'gear',
  'sun',
  'moon',
  'more',
  'check',
  'close',
  'copy',
  'key',
]

describe('Icon', () => {
  it.each(NAMES)('renders an aria-hidden SVG for "%s"', (name) => {
    const { container } = render(Icon, { name })
    const svg = container.querySelector('svg')
    expect(svg).toBeTruthy()
    expect(svg.getAttribute('aria-hidden')).toBe('true')
    expect(svg.getAttribute('viewBox')).toBe('0 0 16 16')
    expect(svg.getAttribute('fill')).toBe('none')
    expect(svg.getAttribute('stroke')).toBe('currentColor')
    expect(svg.getAttribute('stroke-width')).toBe('1.5')
    expect(svg.getAttribute('stroke-linecap')).toBe('square')
    expect(svg.getAttribute('stroke-linejoin')).toBe('miter')
    expect(svg.getAttribute('width')).toBe('16')
    expect(svg.getAttribute('height')).toBe('16')
    expect(svg.querySelectorAll('path').length).toBeGreaterThan(0)
  })

  it.each([12, 14, 16, 18])('supports size %i', (size) => {
    const { container } = render(Icon, { name: 'search', size })
    const svg = container.querySelector('svg')
    expect(svg.getAttribute('width')).toBe(String(size))
    expect(svg.getAttribute('height')).toBe(String(size))
  })

  it('renders nothing and warns in dev for an unknown icon name', () => {
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => {})
    try {
      const { container } = render(Icon, { name: 'sparkle' })
      expect(container.querySelector('svg')).toBeNull()
      expect(warn).toHaveBeenCalledTimes(1)
      expect(warn.mock.calls[0][0]).toContain('sparkle')
    } finally {
      warn.mockRestore()
    }
  })
})
