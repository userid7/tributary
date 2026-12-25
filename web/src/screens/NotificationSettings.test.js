import { describe, it, expect, beforeEach, vi } from 'vitest'
import { render, screen, fireEvent, waitFor, within } from '@testing-library/svelte'
import App from '../App.svelte'
import { route } from '../app/router.svelte.js'
import { session } from '../app/session.svelte.js'
import { clearToasts } from '../ui/toast.svelte.js'

const json = (status, body) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })
const me = { id: 2, username: 'bob', display_name: 'Bob', is_site_admin: false }

const pages = [
  { id: 3, space_key: 'ops', title: 'On-call rota', slug: 'on-call-rota' },
  { id: 7, space_key: 'eng', title: 'Runbook', slug: 'runbook' },
]

let calls

function as(handler) {
  session.status = 'in'
  session.user = me
  calls = []
  globalThis.fetch = vi.fn(async (url, init) => {
    calls.push(`${init?.method ?? 'GET'} ${url}`)
    if (url === '/api/me') return json(200, { user: me })
    if (url === '/api/me/notifications/count') return json(200, { unread: 0 })
    if (url === '/api/spaces')
      return json(200, { spaces: [{ key: 'eng', name: 'Engineering' }, { key: 'ops', name: 'Operations' }] })
    return handler(url, init) ?? json(404, { code: 'not_found', message: 'x' })
  })
}

describe('Notification settings (watched pages)', () => {
  beforeEach(() => {
    clearToasts()
    history.replaceState(null, '', '/profile/notifications')
    route.path = '/profile/notifications'
  })

  it('lists watched pages with the space name and no email setting', async () => {
    as((url) => url === '/api/me/watches' && json(200, { pages }))
    render(App)
    expect(await screen.findByRole('heading', { name: 'Notifications' })).toBeTruthy()
    const link = await screen.findByRole('link', { name: 'Runbook' })
    expect(link.getAttribute('href')).toBe('/s/eng/p/7-runbook')
    expect(screen.getByText('Engineering')).toBeTruthy()
    expect(screen.getByText('Operations')).toBeTruthy()
    expect(screen.getByRole('heading', { name: /Watched pages/ }).textContent).toContain('2')
    expect(screen.queryByRole('switch')).toBeNull()
    expect(screen.queryByText(/email/i)).toBeNull()
  })

  it('Unwatch removes the row, toasts, and Watch again puts it back in order', async () => {
    as((url, init) => {
      if (url === '/api/me/watches') return json(200, { pages })
      if (url === '/api/spaces/ops/pages/3/watch') return new Response(null, { status: 204 })
    })
    render(App)
    await screen.findByRole('link', { name: 'On-call rota' })
    const unwatch = screen.getByRole('button', { name: 'Unwatch On-call rota' })
    unwatch.focus()
    await fireEvent.click(unwatch)
    expect(await screen.findByText('Stopped watching On-call rota.')).toBeTruthy()
    await waitFor(() => expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Unwatch Runbook' })))
    expect(screen.queryByRole('link', { name: 'On-call rota' })).toBeNull()
    expect(calls).toContain('DELETE /api/spaces/ops/pages/3/watch')

    await fireEvent.click(screen.getByRole('button', { name: 'Watch again' }))
    await waitFor(() => expect(calls).toContain('PUT /api/spaces/ops/pages/3/watch'))
    const rows = (await screen.findAllByRole('listitem')).filter((li) => li.querySelector('a[href^="/s/"]'))
    expect(rows.map((li) => within(li).getByRole('link').textContent)).toEqual(['On-call rota', 'Runbook'])
  })

  it('keeps the row and says so when Unwatch fails', async () => {
    as((url) => {
      if (url === '/api/me/watches') return json(200, { pages })
      return json(500, { code: 'x', message: 'x' })
    })
    render(App)
    await screen.findByRole('link', { name: 'Runbook' })
    await fireEvent.click(screen.getByRole('button', { name: 'Unwatch Runbook' }))
    expect(await screen.findByText("Couldn't change watching. Check your connection and try again.")).toBeTruthy()
    expect(screen.getByRole('link', { name: 'Runbook' })).toBeTruthy()
  })

  it('shows the empty state, and an error with a retry', async () => {
    as((url) => url === '/api/me/watches' && json(200, { pages: [] }))
    const first = render(App)
    expect(await screen.findByText("You're not watching any pages")).toBeTruthy()
    first.unmount()

    let fail = true
    as((url) => url === '/api/me/watches' && (fail ? json(500, { code: 'x', message: 'x' }) : json(200, { pages })))
    render(App)
    expect(await screen.findByText("Couldn't load your watched pages.")).toBeTruthy()
    fail = false
    await fireEvent.click(screen.getByRole('button', { name: 'Load watched pages again' }))
    expect(await screen.findByRole('link', { name: 'Runbook' })).toBeTruthy()
  })

  it('says it is loading', async () => {
    as((url) => url === '/api/me/watches' && new Promise(() => {}))
    render(App)
    expect(await screen.findByText('Loading watched pages…', {}, { timeout: 2000 })).toBeTruthy()
  })

  it('Profile has a Notifications link to this screen', async () => {
    as(() => json(200, {}))
    history.replaceState(null, '', '/profile')
    route.path = '/profile'
    render(App)
    const link = await screen.findByRole('link', { name: 'Notifications' })
    expect(link.getAttribute('href')).toBe('/profile/notifications')
  })
})
