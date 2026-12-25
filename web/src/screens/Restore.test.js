import { describe, it, expect, beforeEach, vi } from 'vitest'
import { render, screen, fireEvent, waitFor } from '@testing-library/svelte'
import App from '../App.svelte'
import { route } from '../app/router.svelte.js'
import { session } from '../app/session.svelte.js'
import { clearTreeCache } from '../app/spaceTree.svelte.js'
import { clearToasts, toasts } from '../ui/toast.svelte.js'

const json = (status, body) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })
const user = { id: 2, username: 'bob', display_name: 'Bob', is_site_admin: false }
const now = Math.floor(Date.now() / 1000)
const meta = (version) => ({ version, title: 'Deploys', author: 'Alice', via: null, summary: '', created_at: now - 100 })
const page = (role) => ({
  id: 7, space_key: 'eng', parent_id: null, title: 'Deploys', slug: 'deploys', version: 4,
  markdown: 'Hello', html: '<p>Hello</p>', role, breadcrumbs: [], updated_by: 'Alice',
  updated_via: null, updated_at: now,
})
const diff = { inline: [{ op: 'equal', text: 'Hello' }], lines: [] }

function setup(role, restoreResponse) {
  clearTreeCache()
  clearToasts()
  history.replaceState(null, '', '/s/eng/p/7-deploys/diff?from=2&to=4')
  route.path = '/s/eng/p/7-deploys/diff'
  session.status = 'in'
  session.user = user
  globalThis.fetch = vi.fn(async (url, init) => {
    if (url === '/api/me') return json(200, { user })
    if (url === '/api/spaces/eng/pages/7') return json(200, { page: page(role) })
    if (url.startsWith('/api/spaces/eng/pages/7/diff')) return json(200, { from: meta(2), to: meta(4), diff })
    if (url === '/api/spaces/eng/pages/7/versions/2/restore' && init.method === 'POST') return restoreResponse
    return json(404, { code: 'not_found', message: 'x' })
  })
}

describe('Restore on the Diff screen', () => {
  it('is hidden for viewers', async () => {
    setup('viewer')
    render(App)
    await screen.findByRole('heading', { name: 'Deploys: Compare versions' })
    await screen.findByText('Changes in the text', {}, { timeout: 2000 }).catch(() => {})
    expect(screen.queryByRole('button', { name: 'Restore version 2' })).toBeNull()
  })

  it('asks first, then restores the From version and shows a toast', async () => {
    setup('editor', json(200, { page: { ...page('editor'), version: 5 } }))
    render(App)
    await fireEvent.click(await screen.findByRole('button', { name: 'Restore version 2' }, { timeout: 2000 }))
    expect(screen.getByText(/saves the text of v2 as a new version/)).toBeTruthy()
    expect(globalThis.fetch.mock.calls.some((c) => c[0].includes('/restore'))).toBe(false)
    await fireEvent.click(screen.getByRole('button', { name: 'Restore v2' }))
    await waitFor(() => expect(toasts.map((x) => x.message)).toContain('Restored v2 as v5'))
    expect(location.pathname).toBe('/s/eng/p/7-deploys')
  })

  it('says nothing was saved when that version is already the current text', async () => {
    setup('editor', json(200, { page: { ...page('editor'), version: 4 }, unchanged: true }))
    render(App)
    await fireEvent.click(await screen.findByRole('button', { name: 'Restore version 2' }, { timeout: 2000 }))
    await fireEvent.click(screen.getByRole('button', { name: 'Restore v2' }))
    await waitFor(() => expect(toasts.map((x) => x.message)).toContain('Version 2 is already the current text. Nothing to do.'))
  })

  it('keeps the dialog open and says so when the restore fails', async () => {
    setup('editor', json(500, { code: 'internal', message: 'boom' }))
    render(App)
    await fireEvent.click(await screen.findByRole('button', { name: 'Restore version 2' }, { timeout: 2000 }))
    await fireEvent.click(screen.getByRole('button', { name: 'Restore v2' }))
    expect(await screen.findByText('Not restored.')).toBeTruthy()
    expect(toasts.length).toBe(0)
  })
})
