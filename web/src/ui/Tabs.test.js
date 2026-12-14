import { describe, it, expect } from 'vitest'
import { render, screen, fireEvent } from '@testing-library/svelte'
import Host from './Tabs.test.host.svelte'

describe('Tabs', () => {
  it('links mode renders links with aria-current on the current one', () => {
    render(Host, { mode: 'links' })
    expect(screen.getByRole('link', { name: 'Details' }).getAttribute('aria-current')).toBe('page')
    expect(screen.getByRole('link', { name: 'Members' }).getAttribute('aria-current')).toBeNull()
    expect(screen.queryByRole('tablist')).toBeNull()
  })

  it('panels mode wires tablist, tab, tabpanel and a roving tabindex', () => {
    render(Host)
    expect(screen.getByRole('tablist', { name: 'Space settings' })).toBeTruthy()
    const [a, b] = screen.getAllByRole('tab')
    expect(a.getAttribute('aria-selected')).toBe('true')
    expect(a.getAttribute('tabindex')).toBe('0')
    expect(b.getAttribute('tabindex')).toBe('-1')
    const panel = screen.getByRole('tabpanel')
    expect(panel.getAttribute('aria-labelledby')).toBe(a.id)
    expect(panel.textContent).toContain('Panel a')
  })

  it('arrow keys, Home and End move focus and selection, wrapping at the ends', async () => {
    render(Host)
    const tabs = screen.getAllByRole('tab')
    tabs[0].focus()
    await fireEvent.keyDown(tabs[0], { key: 'ArrowRight' })
    expect(document.activeElement).toBe(tabs[1])
    expect(screen.getByRole('tabpanel').textContent).toContain('Panel b')
    await fireEvent.keyDown(tabs[1], { key: 'End' })
    expect(document.activeElement).toBe(tabs[2])
    await fireEvent.keyDown(tabs[2], { key: 'ArrowRight' })
    expect(document.activeElement).toBe(tabs[0])
    await fireEvent.keyDown(tabs[0], { key: 'ArrowLeft' })
    expect(document.activeElement).toBe(tabs[2])
    await fireEvent.keyDown(tabs[2], { key: 'Home' })
    expect(document.activeElement).toBe(tabs[0])
  })

  it('click selects a tab', async () => {
    render(Host)
    await fireEvent.click(screen.getByRole('tab', { name: 'Trash' }))
    expect(screen.getByRole('tabpanel').textContent).toContain('Panel c')
  })
})
