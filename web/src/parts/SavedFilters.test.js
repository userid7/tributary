import { describe, it, expect, vi, beforeEach } from 'vitest'
import { render, screen, fireEvent, waitFor } from '@testing-library/svelte'
import SavedFilters from './SavedFilters.svelte'
import { toasts, clearToasts } from '../ui/toast.svelte.js'

const json = (status, body) => new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })
const mine = [
  { id: 1, name: 'Bugs for me', query: 'type=bug&assignee=me', created_at: 1 },
  { id: 2, name: 'Done', query: 'category=done', created_at: 2 },
]

let calls
function stub(handler = () => json(404, { code: 'not_found', message: 'x' }), filters = mine) {
  calls = []
  globalThis.fetch = vi.fn(async (url, init) => {
    const method = init?.method ?? 'GET'
    calls.push({ url, method, body: init?.body && JSON.parse(init.body) })
    if (url === '/api/spaces/eng/filters' && method === 'GET') return json(200, { filters })
    return handler(url, init)
  })
}

function show(filters = { category: 'open', type: 'bug' }) {
  const onchange = vi.fn()
  render(SavedFilters, { spaceKey: 'eng', filters, onchange })
  return { onchange }
}
const openList = async () => {
  await fireEvent.click(screen.getByRole('button', { name: 'Saved filters' }))
  return screen.findByRole('list', { name: 'Your saved filters' })
}

const openSave = async () => {
  await fireEvent.click(screen.getByRole('button', { name: 'Saved filters' }))
  await fireEvent.click(await screen.findByRole('button', { name: 'Save current filters…' }))
}

describe('saved filters', () => {
  beforeEach(() => {
    document.body.innerHTML = ''
    clearToasts()
    stub()
  })

  it('saves the list filters as they are under the typed name', async () => {
    stub((url, init) => (init?.method === 'POST' ? json(201, { filter: { id: 3, name: 'Open bugs', query: 'type=bug', created_at: 3 } }) : json(404, {})))
    show()
    await openSave()
    const save = screen.getByRole('button', { name: 'Save' })
    expect(save.disabled).toBe(true)
    await fireEvent.input(screen.getByLabelText('Filter name'), { target: { value: 'Open bugs' } })
    await fireEvent.click(save)
    await waitFor(() => expect(calls.find((c) => c.method === 'POST')?.body).toEqual({ name: 'Open bugs', query: 'type=bug' }))
    await waitFor(() => expect(toasts[0]?.message).toBe('Saved filter Open bugs'))
    expect(screen.queryByLabelText('Filter name')).toBeNull()
  })

  it('puts focus back on Saved filters after a save, from Enter or from the Save button', async () => {
    stub((url, init) => (init?.method === 'POST' ? json(201, { filter: { id: 3, name: 'Open bugs', query: 'type=bug', created_at: 3 } }) : json(404, {})))
    show()
    const trigger = screen.getByRole('button', { name: 'Saved filters' })
    for (const how of ['enter', 'button']) {
      await openSave()
      const field = screen.getByLabelText('Filter name')
      await fireEvent.input(field, { target: { value: 'Open bugs' } })
      if (how === 'enter') await fireEvent.submit(field.closest('form'))
      else await fireEvent.click(screen.getByRole('button', { name: 'Save' }))
      await waitFor(() => expect(screen.queryByLabelText('Filter name')).toBeNull())
      await waitFor(() => expect(document.activeElement).toBe(trigger))
    }
  })

  it('shows the refusal, such as a name already used, and keeps the name', async () => {
    stub(() => json(422, { code: 'invalid', message: 'You already have a saved filter with this name.' }))
    show()
    await openSave()
    await fireEvent.input(screen.getByLabelText('Filter name'), { target: { value: 'Done' } })
    await fireEvent.click(screen.getByRole('button', { name: 'Save' }))
    expect((await screen.findByRole('alert')).textContent).toContain('already have a saved filter')
    expect(screen.getByLabelText('Filter name').value).toBe('Done')
  })

  it('lists the filters when the menu opens, and opening one sets the list query', async () => {
    const { onchange } = show()
    const list = await openList()
    expect(list.querySelectorAll('li')).toHaveLength(2)
    await fireEvent.click(screen.getByRole('button', { name: 'Open Bugs for me' }))
    expect(onchange).toHaveBeenCalledWith({ type: 'bug', assignee: 'me', category: 'open' })
    expect(screen.queryByRole('list', { name: 'Your saved filters' })).toBeNull()
  })

  it('says so when there are none, and when they cannot be read', async () => {
    stub(undefined, [])
    show()
    await openList().catch(() => {})
    expect(await screen.findByText(/No saved filters yet/)).toBeTruthy()
    document.body.innerHTML = ''
    globalThis.fetch = vi.fn(async () => json(500, { code: 'internal', message: 'x' }))
    show()
    await fireEvent.click(screen.getByRole('button', { name: 'Saved filters' }))
    expect((await screen.findByRole('alert')).textContent).toContain('Could not load')
    expect(screen.getByRole('button', { name: 'Try again' })).toBeTruthy()
  })

  it('renames a filter', async () => {
    stub((url, init) => (init?.method === 'PATCH' ? json(200, { filter: { id: 1, name: 'Mine', query: 'type=bug&assignee=me', created_at: 1 } }) : json(404, {})))
    show()
    await openList()
    await fireEvent.click(screen.getByRole('button', { name: 'Rename Bugs for me' }))
    const field = screen.getByLabelText('Rename')
    expect(field.value).toBe('Bugs for me')
    await fireEvent.input(field, { target: { value: 'Mine' } })
    await fireEvent.click(screen.getByRole('button', { name: 'Save name' }))
    await waitFor(() => expect(calls.find((c) => c.method === 'PATCH')).toMatchObject({ url: '/api/spaces/eng/filters/1', body: { name: 'Mine' } }))
    expect(await screen.findByRole('button', { name: 'Open Mine' })).toBeTruthy()
  })

  it('deletes a filter after asking', async () => {
    stub((url, init) => (init?.method === 'DELETE' ? json(200, { ok: true }) : json(404, {})))
    show()
    await openList()
    await fireEvent.click(screen.getByRole('button', { name: 'Delete Done' }))
    expect(calls.some((c) => c.method === 'DELETE')).toBe(false)
    await fireEvent.click(screen.getByRole('button', { name: 'Delete' }))
    await waitFor(() => expect(calls.find((c) => c.method === 'DELETE')?.url).toBe('/api/spaces/eng/filters/2'))
    await waitFor(() => expect(screen.queryByRole('button', { name: 'Open Done' })).toBeNull())
    expect(screen.getByRole('button', { name: 'Open Bugs for me' })).toBeTruthy()
  })

  it('focuses the name field on Rename, and the row button again on Cancel', async () => {
    show()
    await openList()
    await fireEvent.click(screen.getByRole('button', { name: 'Rename Bugs for me' }))
    await waitFor(() => expect(document.activeElement).toBe(screen.getByLabelText('Rename')))
    await fireEvent.click(screen.getByRole('button', { name: 'Cancel' }))
    await waitFor(() => expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Rename Bugs for me' })))
    await fireEvent.click(screen.getByRole('button', { name: 'Delete Done' }))
    await fireEvent.click(screen.getByRole('button', { name: 'Cancel' }))
    await waitFor(() => expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Delete Done' })))
  })

  it('puts focus on Saved filters after Save name and after Delete', async () => {
    stub((url, init) => (init?.method === 'PATCH' ? json(200, { filter: { ...mine[0], name: 'Mine' } }) : json(200, { ok: true })))
    show()
    const trigger = screen.getByRole('button', { name: 'Saved filters' })
    await openList()
    await fireEvent.click(screen.getByRole('button', { name: 'Rename Bugs for me' }))
    await fireEvent.click(screen.getByRole('button', { name: 'Save name' }))
    await waitFor(() => expect(document.activeElement).toBe(trigger))
    await fireEvent.click(screen.getByRole('button', { name: 'Delete Done' }))
    await fireEvent.click(screen.getByRole('button', { name: 'Delete' }))
    await waitFor(() => expect(screen.queryByRole('button', { name: 'Open Done' })).toBeNull())
    await waitFor(() => expect(document.activeElement).toBe(trigger))
  })
})
