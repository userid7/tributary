const STORAGE_KEY = 'tributary-theme'

export const theme = $state({ current: 'light' })

let mediaQuery = null
let mediaListener = null

function getSavedTheme() {
  try {
    const saved = localStorage.getItem(STORAGE_KEY)
    return saved === 'light' || saved === 'dark' ? saved : null
  } catch {
    return null
  }
}

function getSystemTheme() {
  if (typeof window !== 'undefined' && typeof window.matchMedia === 'function') {
    return window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light'
  }
  return 'light'
}

function applyTheme(value) {
  theme.current = value
  if (typeof document !== 'undefined') {
    document.documentElement.setAttribute('data-theme', value)
  }
}

export function initTheme() {
  const saved = getSavedTheme()
  applyTheme(saved ?? getSystemTheme())

  if (mediaQuery && mediaListener && typeof mediaQuery.removeEventListener === 'function') {
    mediaQuery.removeEventListener('change', mediaListener)
  }

  if (typeof window !== 'undefined' && typeof window.matchMedia === 'function') {
    mediaQuery = window.matchMedia('(prefers-color-scheme: dark)')
    mediaListener = (event) => {
      // Only track OS changes while the user has not chosen a theme explicitly.
      if (!getSavedTheme()) {
        applyTheme(event.matches ? 'dark' : 'light')
      }
    }
    if (typeof mediaQuery.addEventListener === 'function') {
      mediaQuery.addEventListener('change', mediaListener)
    }
  }
}

export function setTheme(next) {
  const value = next === 'dark' ? 'dark' : 'light'
  try {
    localStorage.setItem(STORAGE_KEY, value)
  } catch {
    // Ignore storage errors in restricted contexts.
  }
  applyTheme(value)
}

export function toggleTheme() {
  setTheme(theme.current === 'dark' ? 'light' : 'dark')
}

if (typeof window !== 'undefined') {
  initTheme()
}
