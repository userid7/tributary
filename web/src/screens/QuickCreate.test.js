import { describe, it, expect, beforeEach, vi } from 'vitest'
import { render, screen, fireEvent, waitFor, within } from '@testing-library/svelte'
import App from '../App.svelte'
import { route } from '../app/router.svelte.js'
import { session } from '../app/session.svelte.js'

const json = (status, body) => new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })
const me = { id: 2, username: 'bob', display_name: 'Bob', is_site_admin: false }
const statuses = [
  { id: 1, name: 'To do', category: 'todo', position: 0 },
  { id: 4, name: 'Done', category: 'done', position: 3 },
]
const row = (n, over = {}) => ({
  id: 100 + n, key: `ENG-${n}`, number: n, space_key: 'eng', title: `Ticket ${n}`, type: 'task', status: statuses[0],
  assignee: null, priority: 'medium', labels: [], points: null, sprint: null, rank: n, updated_at: 1, ...over,
})
const zero = { tickets: 0, done_tickets: 0, points: 0, done_points: 0 }
const s7 = { id: 7, name: 'Sprint 14', goal: '', starts_on: '2026-12-14', ends_on: '2099-12-25', state: 'active', closed_at: null, totals: zero }
const s8 = { id: 8, name: 'Sprint 15', goal: '', starts_on: null, ends_on: null, state: 'planned', closed_at: null, totals: zero }
const made = (body, n = 50) => ({
  page: { id: 200 + n, title: body.title },
  ticket: { key: `ENG-${n}`, number: n, type: body.type, status: statuses[0], assignee: null, priority: 'medium', labels: [], points: null, sprint: body.sprint_id ?? null },
  events: [],
})

let posts

function setup(screenPath, { role = 'editor', post } = {}) {
  session.status = 'in'
  session.user = me
  posts = []
  let n = 50
  globalThis.fetch = vi.fn(async (url, init) => {
    if (url === '/api/me') return json(200, { user: me })
    if (url === '/api/spaces/eng') return json(200, { space: { key: 'eng', name: 'Engineering', role } })
    if (url === '/api/spaces/eng/tickets/settings') return json(200, { enabled: true, prefix: 'ENG' })
    if (url === '/api/spaces/eng/ticket-statuses') return json(200, { statuses })
    if (url === '/api/spaces/eng/sprints') return json(200, { sprints: [s7, s8] })
    if (url === '/api/spaces/eng/tickets' && init?.method === 'POST') {
      const body = JSON.parse(init.body)
      posts.push(body)
      return post ? post(body) : json(201, made(body, n++))
    }
    if (url.startsWith('/api/spaces/eng/tickets?')) return json(200, { tickets: [row(1, { sprint: 7 }), row(2)], next_cursor: null })
    return json(404, { code: 'not_found', message: 'x' })
  })
  history.replaceState(null, '', screenPath)
  route.path = screenPath
  route.search = ''
  return render(App)
}

// Whole-page role queries are slow in jsdom, so the boxes and columns are found by their drop id and waited for.
const waitDrop = (id) => waitFor(() => expect(document.querySelector(`[data-drop="${id}"]`)).toBeTruthy(), { timeout: 15000 }).then(() => document.querySelector(`[data-drop="${id}"]`))
const opener = (scope) => within(scope).getByRole('button', { name: 'Create ticket' })
const field = (scope) => within(scope).getByPlaceholderText('What needs doing?')
const type = async (scope, text) => fireEvent.input(field(scope), { target: { value: text } })
const enter = (scope) => fireEvent.submit(field(scope).closest('form'))

describe('Quick create on the backlog', { timeout: 30000 }, () => {
  beforeEach(() => {
    document.body.innerHTML = ''
  })

  it('creates in the sprint, shows the ticket at once, and stays open for the next one', async () => {
    setup('/s/eng/tickets/backlog')
    const box = await waitDrop(8)
    await fireEvent.click(opener(box))
    expect(document.activeElement).toBe(field(box))
    await type(box, '  Write the docs ')
    await enter(box)
    await waitFor(() => expect(posts).toEqual([{ title: 'Write the docs', type: 'task', sprint_id: 8 }]))
    await within(box).findByRole('link', { name: 'Write the docs' })
    expect(within(box).getByText('1 ticket')).toBeTruthy()
    expect(field(box).value).toBe('')
    expect(document.activeElement).toBe(field(box))
    await type(box, 'And the changelog')
    await fireEvent.change(within(box).getByLabelText('Type'), { target: { value: 'story' } })
    await enter(box)
    await waitFor(() => expect(posts.at(-1)).toEqual({ title: 'And the changelog', type: 'story', sprint_id: 8 }))
    await within(box).findByRole('link', { name: 'And the changelog' })
  })

  it('creates in the backlog without a sprint', async () => {
    setup('/s/eng/tickets/backlog')
    const box = await waitDrop('backlog')
    await fireEvent.click(opener(box))
    await type(box, 'Loose end')
    await enter(box)
    await waitFor(() => expect(posts).toEqual([{ title: 'Loose end', type: 'task' }]))
  })

  it('does nothing for an empty title, and Escape closes the row', async () => {
    setup('/s/eng/tickets/backlog')
    const box = await waitDrop('backlog')
    await fireEvent.click(opener(box))
    await enter(box)
    expect(posts).toHaveLength(0)
    await fireEvent.keyDown(field(box), { key: 'Escape' })
    expect(within(box).queryByPlaceholderText('What needs doing?')).toBeNull()
    await waitFor(() => expect(document.activeElement).toBe(opener(box)))
  })

  it('closes when focus leaves an empty field, but not one with text', async () => {
    setup('/s/eng/tickets/backlog')
    const box = await waitDrop('backlog')
    await fireEvent.click(opener(box))
    await fireEvent.focusOut(field(box), { relatedTarget: null })
    expect(within(box).queryByPlaceholderText('What needs doing?')).toBeNull()
    await fireEvent.click(opener(box))
    await type(box, 'Half typed')
    await fireEvent.focusOut(field(box), { relatedTarget: null })
    expect(field(box).value).toBe('Half typed')
  })

  it('shows the reason under the field and keeps the typed title', async () => {
    setup('/s/eng/tickets/backlog', { post: () => json(422, { code: 'invalid', message: 'That title is taken.' }) })
    const box = await waitDrop('backlog')
    await fireEvent.click(opener(box))
    await type(box, 'Same again')
    await enter(box)
    expect((await within(box).findByRole('alert')).textContent).toBe('That title is taken.')
    expect(field(box).value).toBe('Same again')
    expect(within(box).queryByRole('link', { name: 'Same again' })).toBeNull()
  })

  it('says it generically when the server is down', async () => {
    setup('/s/eng/tickets/backlog', { post: () => json(500, { code: 'storage', message: 'boom' }) })
    const box = await waitDrop('backlog')
    await fireEvent.click(opener(box))
    await type(box, 'Hello')
    await enter(box)
    expect((await within(box).findByRole('alert')).textContent).toBe('Ticket not created. Check your connection and try again.')
  })

  it('is hidden from viewers', async () => {
    setup('/s/eng/tickets/backlog', { role: 'viewer' })
    const box = await waitDrop('backlog')
    expect(within(box).queryByRole('button', { name: 'Create ticket' })).toBeNull()
  })
})

describe('Quick create on the board', { timeout: 30000 }, () => {
  beforeEach(() => {
    document.body.innerHTML = ''
  })

  it('creates in the column status and the running sprint', async () => {
    setup('/s/eng/tickets/board')
    const col = await waitDrop(1)
    await fireEvent.click(opener(col))
    await type(col, 'From the board')
    await enter(col)
    await waitFor(() => expect(posts).toEqual([{ title: 'From the board', type: 'task', status_id: 1, sprint_id: 7 }]))
    await within(col).findByRole('link', { name: 'From the board' })
    expect(field(col).value).toBe('')
  })

  it('is hidden from viewers', async () => {
    setup('/s/eng/tickets/board', { role: 'viewer' })
    const col = await waitDrop(1)
    expect(within(col).queryByRole('button', { name: 'Create ticket' })).toBeNull()
  })
})
