import { describe, it, expect, vi } from 'vitest'
import { render, screen, fireEvent } from '@testing-library/svelte'
import WatchButton from './WatchButton.svelte'
import Watchers from './Watchers.svelte'
import { rail } from '../app/strings/rail.js'

describe('WatchButton', () => {
  it('reads Watch when off and Watching when on, with aria-pressed following', () => {
    const view = render(WatchButton, { label: 'Watch', onLabel: 'Watching', watching: false })
    expect(screen.getByRole('button', { name: 'Watch' }).getAttribute('aria-pressed')).toBe('false')
    view.unmount()
    render(WatchButton, { label: 'Watch', onLabel: 'Watching', watching: true })
    expect(screen.getByRole('button', { name: 'Watching' }).getAttribute('aria-pressed')).toBe('true')
    expect(screen.queryByRole('button', { name: 'Watch' })).toBeNull()
  })

  it('keeps one label when no on label is given', () => {
    render(WatchButton, { label: 'Watch', watching: true })
    expect(screen.getByRole('button', { name: 'Watch' }).getAttribute('aria-pressed')).toBe('true')
  })

  it('calls ontoggle and ignores clicks while busy', async () => {
    const ontoggle = vi.fn()
    const view = render(WatchButton, { label: 'Watch', ontoggle })
    await fireEvent.click(screen.getByRole('button', { name: 'Watch' }))
    expect(ontoggle).toHaveBeenCalledTimes(1)
    view.unmount()
    render(WatchButton, { label: 'Watch', busy: true, ontoggle })
    await fireEvent.click(screen.getByRole('button', { name: 'Watch' }))
    expect(ontoggle).toHaveBeenCalledTimes(1)
  })

  it('takes the focus back after a busy call dropped it', async () => {
    const view = render(WatchButton, { label: 'Watch', ontoggle: () => {} })
    const button = screen.getByRole('button', { name: 'Watch' })
    button.focus()
    await fireEvent.click(button)
    button.blur() // what a browser does when the focused button is disabled
    await view.rerender({ busy: true })
    await view.rerender({ busy: false })
    expect(document.activeElement).toBe(button)
  })
})

describe('Watchers', () => {
  it('words the count', () => {
    expect(rail.watchersText(3, true)).toBe('You and 2 others')
    expect(rail.watchersText(2, true)).toBe('You and 1 other')
    expect(rail.watchersText(1, true)).toBe('Only you')
    expect(rail.watchersText(1, false)).toBe('1 person')
    expect(rail.watchersText(4, false)).toBe('4 people')
  })

  it('renders the heading and line, and nothing without text', () => {
    const view = render(Watchers, { label: 'Watchers', text: 'You and 2 others' })
    expect(screen.getByText('You and 2 others')).toBeTruthy()
    expect(screen.getByRole('heading', { name: 'Watchers' })).toBeTruthy()
    view.unmount()
    const { container } = render(Watchers, { label: 'Watchers', text: '' })
    expect(container.querySelector('section')).toBeNull()
  })
})
