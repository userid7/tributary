import { describe, it, expect, vi } from 'vitest'
import { render, screen, fireEvent } from '@testing-library/svelte'
import TreePicker from './TreePicker.svelte'
import { move as t } from '../app/strings/move.js'

const samplePages = [
  { id: 1, parent_id: null, title: 'Overview', slug: 'overview', position: 0 },
  { id: 2, parent_id: null, title: 'Guides', slug: 'guides', position: 1 },
  { id: 3, parent_id: 2, title: 'Setup', slug: 'setup', position: 0 },
  { id: 4, parent_id: 3, title: 'Windows', slug: 'windows', position: 0 },
  { id: 5, parent_id: 2, title: 'Deploy', slug: 'deploy', position: 1 },
  { id: 6, parent_id: null, title: 'Changelog', slug: 'changelog', position: 2 },
]

function props(over = {}) {
  return {
    pages: samplePages,
    currentId: 2,
    value: null,
    label: t.parentLabel,
    topLevelLabel: t.topLevel,
    selfReason: t.selfReason,
    childReason: t.childReason,
    loadingLabel: t.loadingTree,
    emptyLabel: t.treeEmpty,
    errorTitle: t.treeErrorTitle,
    errorCause: t.treeError,
    retryLabel: t.retry,
    ...over,
  }
}

describe('TreePicker', () => {
  it('lists Top level first and disables the current page and its subtree with reasons', async () => {
    const onchange = vi.fn()
    render(TreePicker, props({ onchange }))

    const group = screen.getByRole('radiogroup', { name: 'Parent page' })
    const radios = group.querySelectorAll('[role="radio"]')
    expect(radios[0].textContent).toContain('Top level')

    const top = screen.getByRole('radio', { name: 'Top level' })
    const overview = screen.getByRole('radio', { name: 'Overview' })
    const guides = screen.getByRole('radio', { name: 'Guides' })
    const setup = screen.getByRole('radio', { name: 'Setup' })
    const windows = screen.getByRole('radio', { name: 'Windows' })
    const deploy = screen.getByRole('radio', { name: 'Deploy' })
    const changelog = screen.getByRole('radio', { name: 'Changelog' })

    expect(top.disabled).toBe(false)
    expect(overview.disabled).toBe(false)
    expect(changelog.disabled).toBe(false)

    // Current page (Guides) and all its descendants (Setup, Windows, Deploy) are disabled with reasons.
    expect(guides.disabled).toBe(true)
    expect(guides.textContent).toContain('This page')
    for (const child of [setup, windows, deploy]) {
      expect(child.disabled).toBe(true)
      expect(child.textContent).toContain('Child of this page')
    }

    await fireEvent.click(guides)
    await fireEvent.click(windows)
    expect(onchange).not.toHaveBeenCalled()

    await fireEvent.click(overview)
    expect(onchange).toHaveBeenCalledWith(1)
  })

  it('navigates enabled radios with arrow keys, Home, and End, skipping disabled subtree', async () => {
    const onchange = vi.fn()
    render(TreePicker, props({ onchange }))

    const top = screen.getByRole('radio', { name: 'Top level' })
    const overview = screen.getByRole('radio', { name: 'Overview' })
    const changelog = screen.getByRole('radio', { name: 'Changelog' })

    top.focus()
    await fireEvent.keyDown(top, { key: 'ArrowDown' })
    expect(document.activeElement).toBe(overview)
    expect(overview.getAttribute('aria-checked')).toBe('true')
    expect(onchange).toHaveBeenLastCalledWith(1)

    // Next ArrowDown skips Guides, Setup, Windows, Deploy and lands on Changelog.
    await fireEvent.keyDown(overview, { key: 'ArrowDown' })
    expect(document.activeElement).toBe(changelog)
    expect(changelog.getAttribute('aria-checked')).toBe('true')
    expect(onchange).toHaveBeenLastCalledWith(6)

    // ArrowUp skips back over disabled subtree to Overview.
    await fireEvent.keyDown(changelog, { key: 'ArrowUp' })
    expect(document.activeElement).toBe(overview)

    // End / Home jump to last / first enabled radio.
    await fireEvent.keyDown(overview, { key: 'End' })
    expect(document.activeElement).toBe(changelog)
    await fireEvent.keyDown(changelog, { key: 'Home' })
    expect(document.activeElement).toBe(top)
    expect(top.getAttribute('aria-checked')).toBe('true')
  })

  it('shows loading and error states with retry', async () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
    const { unmount } = render(TreePicker, props({ pages: [], status: 'loading' }))
    await vi.advanceTimersByTimeAsync(300)
    expect(screen.getByText('Loading pages…')).toBeTruthy()
    vi.useRealTimers()
    unmount()

    const onretry = vi.fn()
    render(TreePicker, props({ pages: [], status: 'error', onretry }))
    expect(screen.getByText("Couldn't load pages.")).toBeTruthy()
    await fireEvent.click(screen.getByRole('button', { name: 'Try again' }))
    expect(onretry).toHaveBeenCalledTimes(1)
  })
})
