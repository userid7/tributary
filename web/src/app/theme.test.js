import { describe, it, expect, beforeEach, vi } from 'vitest'
import { theme, initTheme, toggleTheme } from './theme.svelte.js'

function mockColorScheme(prefersDark) {
  window.matchMedia = vi.fn().mockImplementation((query) => ({
    matches: query === '(prefers-color-scheme: dark)' ? prefersDark : false,
    media: query,
    addEventListener: vi.fn(),
    removeEventListener: vi.fn(),
  }))
}

describe('theme', () => {
  beforeEach(() => {
    localStorage.clear()
    document.documentElement.removeAttribute('data-theme')
  })

  it('follows the system preference when no choice is saved', () => {
    mockColorScheme(true)
    initTheme()
    expect(theme.current).toBe('dark')
    expect(document.documentElement.getAttribute('data-theme')).toBe('dark')
    expect(localStorage.getItem('tributary-theme')).toBeNull()

    mockColorScheme(false)
    initTheme()
    expect(theme.current).toBe('light')
    expect(document.documentElement.getAttribute('data-theme')).toBe('light')
  })

  it('toggling sets data-theme on html and saves the choice in localStorage', () => {
    mockColorScheme(false)
    initTheme()
    expect(theme.current).toBe('light')

    toggleTheme()
    expect(theme.current).toBe('dark')
    expect(document.documentElement.getAttribute('data-theme')).toBe('dark')
    expect(localStorage.getItem('tributary-theme')).toBe('dark')

    toggleTheme()
    expect(theme.current).toBe('light')
    expect(document.documentElement.getAttribute('data-theme')).toBe('light')
    expect(localStorage.getItem('tributary-theme')).toBe('light')
  })

  it('a saved choice wins over the system preference on load', () => {
    localStorage.setItem('tributary-theme', 'light')
    mockColorScheme(true)
    initTheme()

    expect(theme.current).toBe('light')
    expect(document.documentElement.getAttribute('data-theme')).toBe('light')
  })
})
