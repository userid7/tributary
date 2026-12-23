import { describe, it, expect, beforeEach, vi } from 'vitest'
import { render, screen, fireEvent } from '@testing-library/svelte'
import App from './App.svelte'
// The Showcase mounts parts that import these lazily; preloading them keeps those imports from
// finishing (and loading CSS) after the test environment is torn down.
import './parts/MermaidBlock.svelte'
import './ui/CopyButton.svelte'
import './editor/Editor.svelte'
import { route, go } from './app/router.svelte.js'
import { pushToast, clearToasts } from './ui/toast.svelte.js'
import { session } from './app/session.svelte.js'

describe('App', () => {
  beforeEach(() => {
    clearToasts()
    localStorage.clear()
    document.documentElement.removeAttribute('data-theme')
    history.replaceState(null, '', '/')
    route.path = '/'
    session.status = 'in'
    session.user = { username: 'alice', display_name: 'Alice', is_site_admin: true }
    globalThis.fetch = vi.fn(async () => new Response(JSON.stringify({ user: session.user, spaces: [] }), { status: 200 }))
  })

  it('renders Page not found on unknown paths and mounts ToastHost', async () => {
    history.replaceState(null, '', '/nope')
    route.path = '/nope'
    render(App)
    expect(await screen.findByText('Page not found')).toBeTruthy()
    expect(screen.getByRole('link', { name: 'Back to Home' }).getAttribute('href')).toBe('/')
    expect(screen.getByRole('link', { name: 'Tributary, home' })).toBeTruthy() // the normal app header

    pushToast({ message: 'Saved as v15.' })
    expect(await screen.findByText('Saved as v15.')).toBeTruthy()
  })

  it('renders Showcase at /_showcase in dev and toggles theme', async () => {
    render(App)
    go('/_showcase')
    // The first load compiles every Showcase section, which is slow on a cold run.
    expect(
      await screen.findByRole('heading', { name: 'Tributary UI Showcase' }, { timeout: 25000 }),
    ).toBeTruthy()

    // The Showcase's own toggle comes first; the header-menu samples further down repeat the label.
    const toggle = screen.getAllByRole('button', { name: /Switch to .* theme/ })[0]
    const initial = document.documentElement.getAttribute('data-theme') || 'light'
    await fireEvent.click(toggle)
    const next = document.documentElement.getAttribute('data-theme')
    expect(next).not.toBe(initial)
    // Let Showcase's lazy Editor and MermaidBlock imports settle before happy-dom tears down.
    await Promise.allSettled([import('./editor/Editor.svelte'), import('./parts/MermaidBlock.svelte')])
  }, 45000)
})
