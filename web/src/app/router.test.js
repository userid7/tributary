import { describe, it, expect, beforeEach, vi } from 'vitest'
import { render, screen, fireEvent } from '@testing-library/svelte'
import { tick } from 'svelte'
import { route, go, matchRoute } from './router.svelte.js'
import RouterTestHelper from './router.test.helper.svelte'
import Home from './router.test.home.svelte'
import Space from './router.test.space.svelte'

describe('router', () => {
  const routes = [
    { path: '/', component: Home },
    { path: '/spaces/:slug', component: Space },
  ]

  beforeEach(() => {
    history.replaceState(null, '', '/')
    route.path = '/'
  })

  it('navigating renders the matched component and extracts params', async () => {
    render(RouterTestHelper, { routes })
    expect(screen.getByText('Home view')).toBeTruthy()

    go('/spaces/eng')
    await tick()

    expect(window.location.pathname).toBe('/spaces/eng')
    expect(screen.getByText('Space: eng')).toBeTruthy()
  })

  it('renders Page not found for an unknown path', async () => {
    render(RouterTestHelper, { routes })

    go('/does-not-exist')
    await tick()

    expect(screen.getByText('Page not found')).toBeTruthy()
  })

  it('updates on popstate (back and forward)', async () => {
    render(RouterTestHelper, { routes })
    go('/spaces/docs')
    await tick()
    expect(screen.getByText('Space: docs')).toBeTruthy()

    history.replaceState(null, '', '/')
    window.dispatchEvent(new PopStateEvent('popstate'))
    await tick()

    expect(route.path).toBe('/')
    expect(screen.getByText('Home view')).toBeTruthy()
  })

  it('intercepts internal link clicks', async () => {
    render(RouterTestHelper, { routes })
    const link = document.createElement('a')
    link.setAttribute('href', '/spaces/ops')
    link.textContent = 'Ops'
    document.body.appendChild(link)

    await fireEvent.click(link)
    await tick()

    expect(route.path).toBe('/spaces/ops')
    expect(screen.getByText('Space: ops')).toBeTruthy()
    link.remove()
  })

  it('matchRoute matches exact and param routes and returns null on miss', () => {
    expect(matchRoute(routes, '/')?.component).toBe(Home)
    expect(matchRoute(routes, '/spaces/wiki')).toEqual({
      component: Space,
      params: { slug: 'wiki' },
    })
    expect(matchRoute(routes, '/unknown')).toBeNull()
  })

  it('a trailing * matches the bare path and everything below it', () => {
    const wild = [{ path: '/s/:key/tickets/*', component: Space }]
    expect(matchRoute(wild, '/s/eng/tickets')).toEqual({ component: Space, params: { key: 'eng' } })
    expect(matchRoute(wild, '/s/eng/tickets/board')?.params).toEqual({ key: 'eng' })
    expect(matchRoute(wild, '/s/eng/tickets/sprints/3')?.params).toEqual({ key: 'eng' })
    expect(matchRoute(wild, '/s/eng/other')).toBeNull()
    expect(matchRoute(wild, '/s/eng')).toBeNull()
  })

  it('tracks route.hash and scrolls to decoded heading and block anchors on go', async () => {
    const heading = document.createElement('h2')
    heading.id = 'rollback-plan'
    heading.scrollIntoView = vi.fn()
    const block = document.createElement('p')
    block.id = '^step-3'
    block.scrollIntoView = vi.fn()
    document.body.append(heading, block)

    go('/spaces/eng')
    go('/spaces/eng#rollback-plan')
    expect(route.hash).toBe('#rollback-plan')
    expect(heading.scrollIntoView).toHaveBeenCalledTimes(1)

    go('/spaces/other#%5Estep-3')
    await tick()
    expect(route.hash).toBe('#%5Estep-3')
    expect(block.scrollIntoView).toHaveBeenCalledTimes(1)

    heading.remove()
    block.remove()
  })
})
