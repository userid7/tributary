import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest'
import { screen, fireEvent, waitFor } from '@testing-library/svelte'
import { route, go, hooks } from './router.svelte.js'
import { guardLeave, askToLeave } from './leave.js'

function visit(path) {
  history.replaceState(null, '', path)
  route.path = location.pathname
  route.search = location.search
  route.hash = location.hash
}

const question = () => screen.findByRole('dialog', { name: 'Leave without saving?' })

describe('leave guard', () => {
  let release
  let dirty
  beforeEach(() => {
    document.body.replaceChildren()
    visit('/s/eng/p/7-deploys/edit')
    dirty = true
    release = guardLeave(() => dirty)
  })
  afterEach(() => release())

  it('asks before an in-app navigation and goes on after Leave', async () => {
    go('/s/eng')
    const dialog = await question()
    expect(dialog.textContent).toContain('Your changes stay on this device as a draft.')
    expect(route.path).toBe('/s/eng/p/7-deploys/edit')
    expect(location.pathname).toBe('/s/eng/p/7-deploys/edit')
    await fireEvent.click(screen.getByRole('button', { name: 'Leave' }))
    expect(route.path).toBe('/s/eng')
    expect(location.pathname).toBe('/s/eng')
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())
  })

  it('Keep editing is the default focus and stays on the page', async () => {
    go('/s/eng')
    await question()
    const keep = screen.getByRole('button', { name: 'Keep editing' })
    await waitFor(() => expect(document.activeElement).toBe(keep))
    await fireEvent.click(keep)
    expect(route.path).toBe('/s/eng/p/7-deploys/edit')
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())
  })

  it('Escape stays too, and the question can be asked again', async () => {
    go('/s/eng')
    await question()
    await fireEvent.keyDown(window, { key: 'Escape' })
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())
    expect(route.path).toBe('/s/eng/p/7-deploys/edit')
    go('/s/eng')
    expect(await question()).toBeTruthy()
    await fireEvent.click(screen.getByRole('button', { name: 'Keep editing' }))
  })

  it('passes straight through when nothing is dirty, and for a hash on the same page', async () => {
    go('/s/eng/p/7-deploys/edit#top')
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(route.hash).toBe('#top')
    dirty = false
    go('/s/eng')
    expect(route.path).toBe('/s/eng')
    expect(screen.queryByRole('dialog')).toBeNull()
  })

  it('Back and Forward ask too, and staying puts the address back', async () => {
    history.pushState(null, '', '/s/eng')
    window.dispatchEvent(new PopStateEvent('popstate'))
    const dialog = await question()
    expect(dialog).toBeTruthy()
    expect(route.path).toBe('/s/eng/p/7-deploys/edit')
    await fireEvent.click(screen.getByRole('button', { name: 'Keep editing' }))
    expect(location.pathname).toBe('/s/eng/p/7-deploys/edit')
    expect(route.path).toBe('/s/eng/p/7-deploys/edit')
  })

  it('Back then Leave follows the browser', async () => {
    history.pushState(null, '', '/s/eng')
    window.dispatchEvent(new PopStateEvent('popstate'))
    await question()
    await fireEvent.click(screen.getByRole('button', { name: 'Leave' }))
    expect(route.path).toBe('/s/eng')
  })

  it('a reload or tab close gets the browser prompt only while dirty', () => {
    const event = new Event('beforeunload', { cancelable: true })
    window.dispatchEvent(event)
    expect(event.defaultPrevented).toBe(true)
    dirty = false
    const clean = new Event('beforeunload', { cancelable: true })
    window.dispatchEvent(clean)
    expect(clean.defaultPrevented).toBe(false)
  })

  it('askToLeave serves Cancel buttons: Leave runs the action, Keep editing does not', async () => {
    const act = vi.fn()
    askToLeave(act)
    await question()
    await fireEvent.click(screen.getByRole('button', { name: 'Keep editing' }))
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull())
    expect(act).not.toHaveBeenCalled()
    askToLeave(act)
    await question()
    await fireEvent.click(screen.getByRole('button', { name: 'Leave' }))
    expect(act).toHaveBeenCalledOnce()
  })
})

describe('leave guard registry', () => {
  it('lets go of the router and the browser prompt when the last editor is gone', () => {
    const a = guardLeave(() => true)
    const b = guardLeave(() => true)
    expect(hooks.ask).toBeTypeOf('function')
    a()
    expect(hooks.ask).toBeTypeOf('function')
    b()
    expect(hooks.ask).toBeUndefined()
    const event = new Event('beforeunload', { cancelable: true })
    window.dispatchEvent(event)
    expect(event.defaultPrevented).toBe(false)
    visit('/a')
    go('/b')
    expect(route.path).toBe('/b')
  })

  it('any one dirty editor is enough', async () => {
    visit('/a')
    const clean = guardLeave(() => false)
    const open = guardLeave(() => true)
    go('/b')
    expect(await question()).toBeTruthy()
    expect(route.path).toBe('/a')
    await fireEvent.click(screen.getByRole('button', { name: 'Keep editing' }))
    clean()
    open()
  })
})
