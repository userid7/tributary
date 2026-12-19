import { describe, it, expect, beforeEach, vi } from 'vitest'
import { render, screen, fireEvent, within } from '@testing-library/svelte'
import App from '../App.svelte'
import { route } from '../app/router.svelte.js'
import { session } from '../app/session.svelte.js'

const json = (status, body) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })
const user = { id: 2, username: 'bob', display_name: 'Bob', is_site_admin: false }

const pageHit = {
  id: 7,
  slug: 'deploy-guide',
  title: 'Deployment guide',
  title_ranges: [],
  space: { key: 'eng', name: 'Engineering' },
  snippet: { text: 'Roll back', ranges: [] },
  version: 1,
  updated_by: 'Alice',
  updated_via: null,
  updated_at: 1700000000,
}
const commentHit = {
  comment_id: 31,
  page_id: 9,
  space_key: 'ops',
  page_title: 'Incident review',
  slug: 'incident-review',
  snippet: { text: 'We should deploy slower', ranges: [{ start: 10, end: 16 }] },
}

function search(body) {
  history.replaceState(null, '', '/search?q=deploy')
  route.path = location.pathname
  route.search = location.search
  session.status = 'in'
  session.user = user
  globalThis.fetch = vi.fn(async (url) => {
    if (url === '/api/me') return json(200, { user })
    if (url === '/api/spaces') return json(200, { spaces: [] })
    if (String(url).startsWith('/api/search')) return json(200, { has_more: false, ...body })
    return json(404, { code: 'not_found', message: 'x' })
  })
}

describe('Search results: comments', () => {
  beforeEach(() => document.body.replaceChildren())

  it('lists matching comments after the pages, each linking to its comment anchor with the match marked', async () => {
    search({ results: [pageHit], comments: [commentHit] })
    const { container } = render(App)
    await screen.findByRole('link', { name: 'Deployment guide' })
    const group = await screen.findByRole('region', { name: /Comments/ })
    const link = within(group).getByRole('link', { name: 'Comment on Incident review' })
    expect(link.getAttribute('href')).toBe('/s/ops/p/9-incident-review#comment-31')
    expect(within(group).getByText('1 matching comment')).toBeTruthy()
    expect([...container.querySelectorAll('mark')].map((m) => m.textContent)).toContain('deploy')
  })

  it('shows the comments instead of "No matching pages" when only comments match', async () => {
    search({ results: [], comments: [commentHit] })
    render(App)
    await screen.findByRole('link', { name: 'Comment on Incident review' })
    expect(screen.queryByText('No matching pages')).toBeNull()
  })

  it('draws no comments group when the server returns none', async () => {
    search({ results: [pageHit], comments: [] })
    render(App)
    await screen.findByRole('link', { name: 'Deployment guide' })
    expect(screen.queryByRole('region', { name: /Comments/ })).toBeNull()
  })

  it("follows the link to the comment's anchor on its page", async () => {
    search({ results: [], comments: [commentHit] })
    render(App)
    await fireEvent.click(await screen.findByRole('link', { name: 'Comment on Incident review' }))
    expect(location.pathname).toBe('/s/ops/p/9-incident-review')
    expect(location.hash).toBe('#comment-31')
  })
})
