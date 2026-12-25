import { describe, it, expect, beforeEach, vi } from 'vitest'
import { render, screen, fireEvent, waitFor, within } from '@testing-library/svelte'
import App from '../App.svelte'
import { route } from './router.svelte.js'
import { session } from './session.svelte.js'

const json = (status, body) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })
const alice = { id: 1, username: 'alice', display_name: 'Alice', is_site_admin: false }
const keyOf = (user, id) => `trib:draft:${user}:page:${id}`
const put = (key, savedAt = Date.now()) => localStorage.setItem(key, JSON.stringify({ text: 'x', savedAt }))

let out
beforeEach(() => {
  localStorage.clear()
  session.status = 'loading'
  session.user = null
  history.replaceState(null, '', '/nothing-here')
  route.path = '/nothing-here'
  out = false
  globalThis.fetch = vi.fn(async (url) => {
    if (url === '/api/me') return out ? json(401, { code: 'unauthenticated', message: 'x' }) : json(200, { user: alice })
    if (url === '/api/logout') {
      out = true
      return json(200, { ok: true })
    }
    return json(200, { spaces: [] })
  })
})

const loggedOut = () => globalThis.fetch.mock.calls.some(([url]) => url === '/api/logout')

async function clickLogOut() {
  render(App)
  await screen.findByRole('heading', { name: 'Page not found' })
  await waitFor(() => expect(session.leave).toBeTruthy()) // the header's late pieces, with the Log out question
  await chooseLogOut()
}

// Log out sits in the account menu (DESIGN 7.1 D1).
async function chooseLogOut() {
  await fireEvent.click(await screen.findByRole('button', { name: 'Account menu, Alice' }))
  await fireEvent.click(screen.getByRole('button', { name: 'Log out' }))
}

describe('Log out with drafts on this device', () => {
  it('asks nothing when there are no drafts', async () => {
    put(keyOf('bob', 1)) // someone else's draft does not count
    await clickLogOut()
    await waitFor(() => expect(loggedOut()).toBe(true))
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(localStorage.getItem(keyOf('bob', 1))).not.toBeNull()
  })

  it('does not count an expired draft, and sweeps it', async () => {
    put(keyOf('alice', 1), Date.now() - 31 * 24 * 60 * 60 * 1000)
    await clickLogOut()
    await waitFor(() => expect(loggedOut()).toBe(true))
    expect(localStorage.getItem(keyOf('alice', 1))).toBeNull()
  })

  it('names the count and, on Delete, removes only this person\'s drafts', async () => {
    put(keyOf('alice', 1))
    put('trib:draft:alice:comment:7:new')
    put(keyOf('bob', 1))
    await clickLogOut()
    const dialog = await screen.findByRole('dialog', { name: 'Log out with unsaved drafts?' })
    expect(within(dialog).getByText('You have 2 unsaved drafts on this device.')).toBeTruthy()
    expect(loggedOut()).toBe(false)
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Delete drafts and log out' }))
    await waitFor(() => expect(loggedOut()).toBe(true))
    expect(localStorage.getItem(keyOf('alice', 1))).toBeNull()
    expect(localStorage.getItem('trib:draft:alice:comment:7:new')).toBeNull()
    expect(localStorage.getItem(keyOf('bob', 1))).not.toBeNull()
  })

  it('keeps the drafts on Keep drafts and log out', async () => {
    put(keyOf('alice', 1))
    await clickLogOut()
    const dialog = await screen.findByRole('dialog', { name: 'Log out with unsaved drafts?' })
    expect(within(dialog).getByText('You have 1 unsaved draft on this device.')).toBeTruthy()
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Keep drafts and log out' }))
    await waitFor(() => expect(loggedOut()).toBe(true))
    expect(localStorage.getItem(keyOf('alice', 1))).not.toBeNull()
  })

  it('stays signed in on Cancel and on Escape', async () => {
    put(keyOf('alice', 1))
    await clickLogOut()
    let dialog = await screen.findByRole('dialog', { name: 'Log out with unsaved drafts?' })
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Cancel' }))
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())
    expect(loggedOut()).toBe(false)
    expect(session.status).toBe('in')

    await chooseLogOut()
    dialog = await screen.findByRole('dialog', { name: 'Log out with unsaved drafts?' })
    await fireEvent.keyDown(dialog, { key: 'Escape' })
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())
    expect(loggedOut()).toBe(false)
    expect(localStorage.getItem(keyOf('alice', 1))).not.toBeNull()
  })
})
