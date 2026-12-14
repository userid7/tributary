import { describe, it, expect, vi } from 'vitest'
import { render, screen, fireEvent } from '@testing-library/svelte'
import { tick } from 'svelte'
import Host from './Menu.test.host.svelte'

async function open(props = {}) {
  render(Host, props)
  const trigger = screen.getByRole('button', { name: 'Page actions' })
  trigger.focus()
  await fireEvent.click(trigger)
  await tick()
  return trigger
}

describe('Menu', () => {
  it('opens an ARIA menu and focuses the first item', async () => {
    const trigger = await open()
    expect(trigger.getAttribute('aria-haspopup')).toBe('menu')
    expect(screen.getByRole('menu')).toBeTruthy()
    expect(document.activeElement).toBe(screen.getByRole('menuitem', { name: 'Rename' }))
  })

  it('arrow keys, Home and End move focus, skipping disabled items and wrapping', async () => {
    await open()
    const menu = screen.getByRole('menu')
    const rename = screen.getByRole('menuitem', { name: 'Rename' })
    const trash = screen.getByRole('menuitem', { name: 'Move to trash' })
    await fireEvent.keyDown(rename, { key: 'ArrowDown' })
    expect(document.activeElement).toBe(trash)
    await fireEvent.keyDown(trash, { key: 'ArrowDown' })
    expect(document.activeElement).toBe(rename)
    await fireEvent.keyDown(rename, { key: 'ArrowUp' })
    expect(document.activeElement).toBe(trash)
    await fireEvent.keyDown(trash, { key: 'Home' })
    expect(document.activeElement).toBe(rename)
    await fireEvent.keyDown(rename, { key: 'End' })
    expect(document.activeElement).toBe(trash)
    expect(menu.contains(document.activeElement)).toBe(true)
  })

  it('Escape closes and returns focus to the trigger', async () => {
    const trigger = await open()
    await fireEvent.keyDown(window, { key: 'Escape' })
    await tick()
    expect(screen.queryByRole('menu')).toBeNull()
    expect(document.activeElement).toBe(trigger)
  })

  it('outside click closes the menu', async () => {
    await open()
    await fireEvent.click(screen.getByRole('button', { name: 'Outside' }))
    await tick()
    expect(screen.queryByRole('menu')).toBeNull()
  })

  it('choosing an item runs it, closes and refocuses the trigger', async () => {
    const onpick = vi.fn()
    const trigger = await open({ onpick })
    await fireEvent.click(screen.getByRole('menuitem', { name: 'Move to trash' }))
    await tick()
    expect(onpick).toHaveBeenCalledWith('delete')
    expect(screen.queryByRole('menu')).toBeNull()
    expect(document.activeElement).toBe(trigger)
  })

  it('marks danger items and disables disabled ones', async () => {
    await open()
    expect(screen.getByRole('menuitem', { name: 'Move to trash' }).getAttribute('data-danger')).toBe('true')
    expect(screen.getByRole('menuitem', { name: 'Move' }).disabled).toBe(true)
  })
})
