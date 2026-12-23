import { describe, it, expect, beforeEach, vi } from 'vitest'
import { render, screen, fireEvent } from '@testing-library/svelte'
import App from '../App.svelte'
import { route } from './router.svelte.js'
import { session } from './session.svelte.js'
import { clearToasts } from '../ui/toast.svelte.js'

// A screen whose file is gone (the tab is older than the upgrade): the import rejects.
vi.doMock('../screens/Inbox.svelte', () => {
  throw new Error('Failed to fetch dynamically imported module')
})

describe('a screen that cannot be loaded', () => {
  beforeEach(() => {
    clearToasts()
    session.status = 'in'
    session.user = { id: 2, username: 'bob', display_name: 'Bob', is_site_admin: false }
    globalThis.fetch = vi.fn(async () => new Response(JSON.stringify({ user: session.user }), { status: 200 }))
  })

  it('shows a line instead of a blank screen, and a notice with a Reload button', async () => {
    history.replaceState(null, '', '/inbox')
    route.path = '/inbox'
    const reload = vi.fn()
    vi.stubGlobal('location', { ...window.location, reload, pathname: '/inbox', search: '', hash: '' })
    render(App)
    expect(await screen.findByText("This screen couldn't be loaded.")).toBeTruthy()
    expect(await screen.findByText('Tributary was updated. Reload to get the new version.')).toBeTruthy()
    await fireEvent.click(screen.getByRole('button', { name: 'Reload' }))
    expect(reload).toHaveBeenCalledOnce()
    vi.unstubAllGlobals()
  })
})
