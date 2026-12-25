import { describe, it, expect, beforeEach, vi } from 'vitest'
import { render, waitFor } from '@testing-library/svelte'
import App from '../App.svelte'
import { route } from './router.svelte.js'
import { session } from './session.svelte.js'
import { clearTreeCache } from './spaceTree.svelte.js'
import Host from './title.test.host.svelte'
import { titleParts, titleOf } from './title.svelte.js'
import { setDetail } from './titleDetail.svelte.js'

const title = (path, ctx) => titleOf(titleParts(path, ctx))

describe('titleOf and titleParts', () => {
  it('Home is Tributary alone; every other route names itself first', () => {
    expect(title('/')).toBe('Tributary')
    expect(title('/search')).toBe('Search · Tributary')
    expect(title('/inbox')).toBe('Inbox · Tributary')
    expect(title('/tickets')).toBe('My tickets · Tributary')
    expect(title('/profile')).toBe('Profile · Tributary')
    expect(title('/profile/agents/connect')).toBe('Connect an agent · Tributary')
    expect(title('/profile/notifications')).toBe('Notification settings · Tributary')
    expect(title('/login')).toBe('Log in · Tributary')
    expect(title('/admin/users')).toBe('Users · Admin · Tributary')
    expect(title('/admin/users/vera')).toBe('vera · Users · Admin · Tributary')
    expect(title('/admin/groups/4')).toBe('Groups · Admin · Tributary')
    expect(title('/admin/audit')).toBe('Audit log · Admin · Tributary')
  })

  it('does not repeat the app name when the space is called like the app', () => {
    const space = 'Tributary'
    expect(title('/s/trib/tickets', { space })).toBe('Tickets · Tributary')
    expect(title('/s/trib', { space })).toBe('Tributary')
    expect(title('/s/trib/p/7-deploys', { space, detail: 'Deploys' })).toBe('Deploys · Tributary')
  })

  it('space routes add the space name, pages and tickets add their own title', () => {
    const space = 'Engineering'
    expect(title('/s/eng', { space })).toBe('Engineering · Tributary')
    expect(title('/s/eng')).toBe('eng · Tributary')
    expect(title('/s/eng/new', { space })).toBe('New page · Engineering · Tributary')
    expect(title('/s/eng/p/7-deploys', { space, detail: 'Deploys' })).toBe('Deploys · Engineering · Tributary')
    expect(title('/s/eng/p/7-deploys/edit', { space, detail: 'Deploys' })).toBe('Edit · Deploys · Engineering · Tributary')
    expect(title('/s/eng/p/7-deploys/history', { space, detail: 'Deploys' })).toBe('History · Deploys · Engineering · Tributary')
    expect(title('/s/eng/p/7-deploys/diff', { space, detail: 'Deploys' })).toBe('Compare versions · Deploys · Engineering · Tributary')
    expect(title('/s/eng/t/74', { space, detail: 'ENG-74 README for agents' })).toBe('ENG-74 README for agents · Tributary')
    expect(title('/s/eng/t/74', { space })).toBe('Ticket · Tributary')
    expect(title('/s/eng/t/74/edit', { space, detail: 'README' })).toBe('Edit · README · Engineering · Tributary')
    expect(title('/s/eng/tickets', { space })).toBe('Tickets · Engineering · Tributary')
    expect(title('/s/eng/tickets/list', { space })).toBe('Tickets · Engineering · Tributary')
    expect(title('/s/eng/tickets/board', { space })).toBe('Board · Engineering · Tributary')
    expect(title('/s/eng/tickets/backlog', { space })).toBe('Backlog · Engineering · Tributary')
    expect(title('/s/eng/tickets/sprints/7', { space })).toBe('Sprint report · Engineering · Tributary')
    expect(title('/s/eng/tickets/epics', { space })).toBe('Epics · Engineering · Tributary')
    expect(title('/s/eng/settings', { space })).toBe('Space settings · Engineering · Tributary')
    expect(title('/s/eng/settings/members', { space })).toBe('Members · Space settings · Engineering · Tributary')
  })

  it('an unknown route says so and uses no em dash', () => {
    expect(title('/nope')).toBe('Page not found · Tributary')
    expect(title('/s/eng/nope', { space: 'Engineering' })).toBe('Page not found · Tributary')
    expect(title('/constructor')).toBe('Page not found · Tributary')
  })
})

const json = (status, body) => new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })

describe('the tab title in the app', () => {
  beforeEach(() => {
    clearTreeCache()
    session.status = 'in'
    session.user = { id: 2, username: 'bob', display_name: 'Bob', is_site_admin: false }
    globalThis.fetch = vi.fn(async (url) =>
      url === '/api/spaces/eng' ? json(200, { space: { key: 'eng', name: 'Engineering', role: 'editor' } }) : json(404, { code: 'not_found', message: 'x' }),
    )
  })

  it('the App sets the title for an unknown route', async () => {
    history.replaceState(null, '', '/nope')
    route.path = '/nope'
    render(App)
    await waitFor(() => expect(document.title).toBe('Page not found · Tributary'))
  })

  it('loads the space name once, and a screen can add the page title for its own path only', async () => {
    history.replaceState(null, '', '/s/eng/p/7-deploys')
    route.path = '/s/eng/p/7-deploys'
    const { unmount } = render(Host)
    await waitFor(() => expect(document.title).toBe('Engineering · Tributary'))
    expect(globalThis.fetch.mock.calls.filter(([u]) => u === '/api/spaces/eng').length).toBe(1)
    setDetail('Deploys')
    await waitFor(() => expect(document.title).toBe('Deploys · Engineering · Tributary'))
    route.path = '/s/eng/p/8-other'
    await waitFor(() => expect(document.title).toBe('Engineering · Tributary'))
    unmount()
  })

  it('says what is shown when the person may not see the screen (F28)', async () => {
    history.replaceState(null, '', '/s/eng/settings/members')
    route.path = '/s/eng/settings/members'
    const { unmount } = render(Host)
    await waitFor(() => expect(document.title).toBe('Space settings · Engineering · Tributary'))
    route.path = '/admin/users'
    await waitFor(() => expect(document.title).toBe('Page not found · Tributary'))
    unmount()
  })

  it('the forced password screen has its own title', async () => {
    render(Host, { status: 'must_change' })
    await waitFor(() => expect(document.title).toBe('Choose a new password · Tributary'))
  })
})
