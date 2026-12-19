import { describe, it, expect, beforeEach, vi } from 'vitest'
import { render, screen, fireEvent, waitFor } from '@testing-library/svelte'
import App from '../App.svelte'
import { route } from '../app/router.svelte.js'
import { session } from '../app/session.svelte.js'

const json = (status, body) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })
const user = { id: 2, username: 'bob', display_name: 'Bob', is_site_admin: false }
const page = {
  id: 7,
  space_key: 'eng',
  parent_id: null,
  title: 'Deploys',
  slug: 'deploys',
  version: 4,
  markdown: 'Hello @ayu\n',
  html: '<p>Hello</p>',
  role: 'editor',
  breadcrumbs: [],
  updated_by: 'Alice',
  updated_via: null,
  updated_at: Math.floor(Date.now() / 1000) - 60,
}

function server(put) {
  history.replaceState(null, '', '/s/eng/p/7-deploys/edit')
  route.path = location.pathname
  session.status = 'in'
  session.user = user
  globalThis.fetch = vi.fn(async (url, init) => {
    if (url === '/api/me') return json(200, { user })
    if (url === '/api/spaces/eng/pages/7' && init?.method === 'GET') return json(200, { page })
    if (url === '/api/spaces') return json(200, { spaces: [{ key: 'eng', name: 'Engineering' }] })
    if (String(url).startsWith('/api/spaces/eng/people?')) {
      const q = new URL(url, 'http://x').searchParams.get('q')
      const all = [{ username: 'ayu', display_name: 'Ayu Pratiwi', can_see: false }]
      return json(200, { people: all.filter((p) => p.username.startsWith(q)) })
    }
    if (init?.method === 'PUT') return put(JSON.parse(init.body))
    return json(404, { code: 'not_found', message: 'x' })
  })
}

describe('Edit page: mentions', () => {
  beforeEach(() => document.body.replaceChildren())

  it('after a save that mentions someone who cannot see the space, says so and waits for the person to open the page', async () => {
    server(() => json(200, { page: { ...page, version: 5 }, mentions_without_access: ['ayu'] }))
    render(App)
    await waitFor(() => expect(document.querySelector('.ProseMirror')).toBeTruthy(), { timeout: 15000 })
    await fireEvent.click(screen.getByRole('button', { name: 'Save page' }))
    expect(
      await screen.findByText("@ayu can't see Engineering, so Ayu Pratiwi didn't get a notification. Ask a space admin to add them."),
    ).toBeTruthy()
    expect(location.pathname).toBe('/s/eng/p/7-deploys/edit')
    expect(screen.getByRole('link', { name: 'Open the page' }).getAttribute('href')).toBe('/s/eng/p/7-deploys')
  })

  it('goes straight to the page when everyone mentioned can be told', async () => {
    server(() => json(200, { page: { ...page, version: 5 }, mentions_without_access: [] }))
    render(App)
    await waitFor(() => expect(document.querySelector('.ProseMirror')).toBeTruthy(), { timeout: 15000 })
    await fireEvent.click(screen.getByRole('button', { name: 'Save page' }))
    await waitFor(() => expect(location.pathname).toBe('/s/eng/p/7-deploys'))
  })
})
