import { describe, it, expect, vi } from 'vitest'
import { render, screen, fireEvent, waitFor } from '@testing-library/svelte'
import SpaceMembersPanel from './SpaceMembersPanel.svelte'

const json = (status, body) => new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })

// F4: focus after a member change.
function open({ refuseRole = false } = {}) {
  let members = [{ username: 'bob', display_name: 'Bob', role: 'viewer', direct: 'viewer', groups: [] }]
  globalThis.fetch = vi.fn(async (url, init = {}) => {
    const method = init.method ?? 'GET'
    if (url.endsWith('/groups')) return json(200, { groups: [], available_groups: [] })
    if (method === 'PUT') {
      if (refuseRole) return json(422, { code: 'invalid', message: 'A space needs an admin.' })
      const username = decodeURIComponent(url.split('/').pop())
      const { role } = JSON.parse(init.body)
      const m = { username, display_name: members.find((x) => x.username === username)?.display_name ?? username, role, direct: role, groups: [] }
      members = [...members.filter((x) => x.username !== username), m]
      return json(200, {})
    }
    return json(200, { members })
  })
  render(SpaceMembersPanel, { spaceKey: 'eng', spaceName: 'Engineering', onchanged: async () => true })
}

describe('SpaceMembersPanel focus', () => {
  it('Add leaves the add field ready for the next person', async () => {
    open()
    const field = await screen.findByLabelText('Username')
    await fireEvent.input(field, { target: { value: 'carol' } })
    const add = screen.getByRole('button', { name: 'Add' })
    add.focus()
    await fireEvent.click(add)
    add.disabled = false
    add.blur() // a browser drops focus when the busy button disables; happy-dom does not
    await screen.findByLabelText('Role for carol')
    await waitFor(() => expect(document.activeElement).toBe(screen.getByLabelText('Username')))
  })

  it.each([false, true])('a role change stays on its select (refused: %s)', async (refuseRole) => {
    open({ refuseRole })
    const select = await screen.findByLabelText('Role for Bob')
    select.focus()
    await fireEvent.change(select, { target: { value: 'editor' } })
    if (refuseRole) await screen.findByText('A space needs an admin.')
    else await waitFor(() => expect(globalThis.fetch.mock.calls.length).toBeGreaterThan(3))
    await waitFor(() => expect(document.activeElement).toBe(screen.getByLabelText('Role for Bob')))
  })
})
