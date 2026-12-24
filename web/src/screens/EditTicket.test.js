import { describe, it, expect, beforeEach, vi } from 'vitest'
import { render, screen, waitFor } from '@testing-library/svelte'
import App from '../App.svelte'
import { route } from '../app/router.svelte.js'
import { session } from '../app/session.svelte.js'

const json = (status, body) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })
const user = { id: 2, username: 'bob', display_name: 'Bob', is_site_admin: false }

function visit(path) {
  history.replaceState(null, '', path)
  route.path = location.pathname
}

function as(handler) {
  session.status = 'in'
  session.user = user
  globalThis.fetch = vi.fn(async (url) => (url === '/api/me' ? json(200, { user }) : handler(url)) ?? json(404, { code: 'not_found', message: 'x' }))
}

const page = (over = {}) => ({
  id: 7,
  space_key: 'eng',
  kind: 'ticket',
  title: 'Fix login',
  slug: 'fix-login',
  version: 2,
  markdown: 'Steps\n',
  html: '<p>Steps</p>',
  role: 'editor',
  breadcrumbs: [],
  attachments: [],
  updated_by: 'Alice',
  updated_via: null,
  updated_at: Math.floor(Date.now() / 1000) - 60,
  ...over,
})
const ticket = { key: 'ENG-3', number: 3 }
const waitForEditor = () => waitFor(() => expect(document.querySelector('.ProseMirror')).toBeTruthy(), { timeout: 15000 })

describe('Edit ticket', () => {
  beforeEach(() => visit('/s/eng/t/3/edit'))

  it('has its own address and words, and Cancel returns to the ticket', async () => {
    as((url) => url === '/api/spaces/eng/tickets/3' && json(200, { page: page(), ticket, events: [] }))
    render(App)
    expect(await screen.findByRole('heading', { name: 'Edit ticket' })).toBeTruthy()
    await waitForEditor()
    expect(screen.getByRole('button', { name: 'Save ticket' })).toBeTruthy()
    expect(screen.queryByRole('button', { name: 'Save page' })).toBeNull()
    expect(screen.getByText('Shown in the ticket history.')).toBeTruthy()
    expect(screen.getByText(/stay attached to the ticket/)).toBeTruthy()
    expect(screen.getByRole('link', { name: 'Cancel' }).getAttribute('href')).toBe('/s/eng/t/3')
  })

  it('viewers get the ticket words in the refusal', async () => {
    as(() => json(200, { page: page({ role: 'viewer' }), ticket, events: [] }))
    render(App)
    expect(await screen.findByText("You can't edit this ticket")).toBeTruthy()
  })

  it('the old page address of a ticket moves to the new one without a history entry', async () => {
    visit('/s/eng/p/7-fix-login/edit')
    const before = history.length
    as((url) => (url === '/api/spaces/eng/pages/7' && json(200, { page: page(), ticket })) || (url === '/api/spaces/eng/tickets/3' && json(200, { page: page(), ticket, events: [] })))
    render(App)
    await waitFor(() => expect(location.pathname).toBe('/s/eng/t/3/edit'))
    expect(history.length).toBe(before)
    expect(await screen.findByRole('heading', { name: 'Edit ticket' })).toBeTruthy()
  })
})
