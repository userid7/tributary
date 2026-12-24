import { describe, it, expect, beforeEach, vi } from 'vitest'
import { render, screen, fireEvent, waitFor } from '@testing-library/svelte'
import App from '../App.svelte'
import { route } from '../app/router.svelte.js'
import { session } from '../app/session.svelte.js'
import { clearTreeCache } from '../app/spaceTree.svelte.js'
import { clearToasts } from '../ui/toast.svelte.js'

const json = (status, body) => new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })
const user = { id: 2, username: 'bob', display_name: 'Bob', is_site_admin: false }

// Line 3 is inside a code fence: it is not a box, so the server gives it no data-line.
const markdown = '- [ ] buy milk\n```\n- [ ] not a task\n```\n- [x] ship it\n  - [ ] nested step\n'
const box = (line, checked, text) =>
  `<li class="task-list-item"><input type="checkbox" class="task-list-item-checkbox" data-line="${line}"${checked ? ' checked=""' : ''} disabled="" /> ${text}</li>`
const html = `<ul class="contains-task-list">${box(1, false, 'buy milk')}</ul><pre><code>- [ ] not a task\n</code></pre><ul class="contains-task-list">${box(5, true, 'ship it')}</ul>`
const nestedHtml = `<ul class="contains-task-list"><li class="task-list-item"><input type="checkbox" class="task-list-item-checkbox" data-line="5" checked="" disabled="" /> ship it<ul class="contains-task-list">${box(6, false, 'nested step')}</ul></li></ul>`

const page = (over = {}) => ({
  id: 7, space_key: 'eng', parent_id: null, title: 'Plan', slug: 'plan', version: 4, markdown, html,
  role: 'editor', breadcrumbs: [], updated_by: 'Alice', updated_via: null, updated_at: Math.floor(Date.now() / 1000) - 60,
  headings: [], linked_from: [], mentioned_in: [], ...over,
})

let puts
// The title row's actions are a lazy part: wait for them, so no import is still running when the test ends.
const loaded = () => screen.findByRole('button', { name: 'Watch' })
function as(current, put) {
  session.status = 'in'
  session.user = user
  puts = []
  globalThis.fetch = vi.fn(async (url, init) => {
    if (url === '/api/me') return json(200, { user })
    if (url === '/api/spaces/eng/pages/7' && init?.method === 'PUT') {
      puts.push(JSON.parse(init.body))
      return put(puts.at(-1))
    }
    if (url === '/api/spaces/eng/pages/7') return json(200, { page: current })
    return json(404, { code: 'not_found', message: 'x' })
  })
}

describe('Task boxes on the page view', () => {
  beforeEach(() => {
    clearTreeCache()
    clearToasts()
    history.replaceState(null, '', '/s/eng/p/7-plan')
    route.path = location.pathname
  })

  it('an editor ticks a box: only that line changes, on the page version, and the box keeps focus', async () => {
    const saved = page({ version: 5, markdown: markdown.replace('- [ ] buy milk', '- [x] buy milk'), html: html.replace('data-line="1"', 'data-line="1" checked=""') })
    as(page(), () => json(200, { page: saved }))
    render(App)
    await loaded()
    const milk = await screen.findByRole('checkbox', { name: 'buy milk' })
    await waitFor(() => expect(milk.disabled).toBe(false))
    await fireEvent.click(milk)
    await waitFor(() => expect(puts).toHaveLength(1))
    expect(puts[0]).toEqual({ markdown: markdown.replace('- [ ] buy milk', '- [x] buy milk'), summary: 'Ticked a task', base_version: 4 })
    await waitFor(() => expect(screen.getByRole('checkbox', { name: 'buy milk' }).checked).toBe(true))
    await waitFor(() => expect(document.activeElement).toBe(screen.getByRole('checkbox', { name: 'buy milk' })))
    expect(screen.getByRole('checkbox', { name: 'buy milk' }).disabled).toBe(false)
    expect(screen.getByText('v5')).toBeTruthy()
  })

  it('unticking maps to its own line even with a code block of lookalikes above it', async () => {
    as(page(), () => json(200, { page: page({ version: 5 }) }))
    render(App)
    await loaded()
    const ship = await screen.findByRole('checkbox', { name: 'ship it' })
    await waitFor(() => expect(ship.disabled).toBe(false))
    await fireEvent.click(ship)
    await waitFor(() => expect(puts).toHaveLength(1))
    expect(puts[0].markdown).toBe(markdown.replace('- [x] ship it', '- [ ] ship it'))
    expect(puts[0].summary).toBe('Unticked a task')
  })

  it('a nested box is named by its own text and maps to its own line', async () => {
    as(page({ html: nestedHtml }), () => json(200, { page: page({ version: 5, html: nestedHtml }) }))
    render(App)
    await loaded()
    const nested = await screen.findByRole('checkbox', { name: 'nested step' })
    expect(screen.getByRole('checkbox', { name: 'ship it' })).toBeTruthy()
    await waitFor(() => expect(nested.disabled).toBe(false))
    await fireEvent.click(nested)
    await waitFor(() => expect(puts).toHaveLength(1))
    expect(puts[0].markdown).toBe(markdown.replace('  - [ ] nested step', '  - [x] nested step'))
  })

  it('a newer version exists: the box goes back, a notice offers Reload, nothing else changes', async () => {
    as(page(), () => json(409, { code: 'conflict', message: 'stale', current: 6, page: page({ version: 6 }) }))
    render(App)
    await loaded()
    const milk = await screen.findByRole('checkbox', { name: 'buy milk' })
    await waitFor(() => expect(milk.disabled).toBe(false))
    await fireEvent.click(milk)
    expect(await screen.findByText('This page changed. Reload to see the latest version.')).toBeTruthy()
    expect(screen.getByRole('button', { name: 'Reload' })).toBeTruthy()
    await screen.findByRole('button', { name: 'Dismiss' })
    await waitFor(() => expect(screen.getByRole('checkbox', { name: 'buy milk' }).checked).toBe(false))
    expect(screen.getByRole('checkbox', { name: 'buy milk' }).disabled).toBe(false)
    expect(screen.getByText('v4')).toBeTruthy()
  })

  it('a failed save puts the box back and says so', async () => {
    as(page(), () => json(500, { code: 'internal', message: 'boom' }))
    render(App)
    await loaded()
    const milk = await screen.findByRole('checkbox', { name: 'buy milk' })
    await waitFor(() => expect(milk.disabled).toBe(false))
    await fireEvent.click(milk)
    expect(await screen.findByText("Couldn't save the task. Check your connection and try again.")).toBeTruthy()
    await screen.findByRole('button', { name: 'Dismiss' })
    expect(screen.getByRole('checkbox', { name: 'buy milk' }).checked).toBe(false)
  })

  it('a viewer sees the boxes disabled and nothing is saved', async () => {
    as(page({ role: 'viewer' }), () => json(200, { page: page() }))
    render(App)
    await loaded()
    const milk = await screen.findByRole('checkbox', { name: 'buy milk' })
    await new Promise((r) => setTimeout(r, 50))
    expect(milk.disabled).toBe(true)
    await fireEvent.click(milk)
    expect(puts).toHaveLength(0)
  })
})
