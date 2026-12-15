import { describe, it, expect, vi } from 'vitest'
import { render, screen, fireEvent } from '@testing-library/svelte'
import { tick } from 'svelte'
import Tree from './Tree.svelte'

const sampleItems = [
  {
    id: 'overview',
    label: 'Overview',
    href: '/s/eng/overview',
  },
  {
    id: 'guides',
    label: 'Guides',
    href: '/s/eng/guides',
    children: [
      {
        id: 'setup',
        label: 'Local setup',
        href: '/s/eng/guides/setup',
        children: [
          {
            id: 'windows',
            label: 'Windows notes',
            href: '/s/eng/guides/setup/windows',
          },
        ],
      },
      {
        id: 'deploy',
        label: 'Deploy',
        href: '/s/eng/guides/deploy',
      },
    ],
  },
  {
    id: 'changelog',
    label: 'Changelog',
    href: '/s/eng/changelog',
  },
]

describe('Tree and TreeItem', () => {
  it('renders ARIA tree, treeitem, group, levels, expanded/selected states, and one tab stop', () => {
    render(Tree, {
      label: 'Pages',
      items: sampleItems,
      selected: 'setup',
      expanded: ['guides'],
    })

    const tree = screen.getByRole('tree', { name: 'Pages' })
    expect(tree).toBeTruthy()
    expect(screen.getAllByRole('group')).toHaveLength(1)

    const overview = screen.getByRole('treeitem', { name: 'Overview' })
    const guides = screen.getByRole('treeitem', { name: 'Guides' })
    const setup = screen.getByRole('treeitem', { name: 'Local setup' })
    const deploy = screen.getByRole('treeitem', { name: 'Deploy' })
    const changelog = screen.getByRole('treeitem', { name: 'Changelog' })

    expect(overview.getAttribute('aria-level')).toBe('1')
    expect(overview.hasAttribute('aria-expanded')).toBe(false)
    expect(overview.getAttribute('aria-selected')).toBe('false')

    expect(guides.getAttribute('aria-level')).toBe('1')
    expect(guides.getAttribute('aria-expanded')).toBe('true')
    expect(guides.getAttribute('aria-selected')).toBe('false')

    expect(setup.getAttribute('aria-level')).toBe('2')
    expect(setup.getAttribute('aria-expanded')).toBe('false')
    expect(setup.getAttribute('aria-selected')).toBe('true')
    expect(screen.getByRole('link', { name: 'Local setup' }).getAttribute('aria-current')).toBe('page')
    expect(screen.getByRole('link', { name: 'Overview' }).hasAttribute('aria-current')).toBe(false)

    expect(deploy.getAttribute('aria-level')).toBe('2')
    expect(changelog.getAttribute('aria-level')).toBe('1')

    expect(screen.queryByRole('treeitem', { name: 'Windows notes' })).toBeNull()

    const tabStops = [...tree.querySelectorAll('[tabindex="0"]')]
    expect(tabStops).toHaveLength(1)
    expect(tabStops[0]).toBe(setup)
  })

  it('navigates with Up, Down, Right, Left, Home, End and activates with Enter', async () => {
    const onselect = vi.fn()
    render(Tree, {
      label: 'Pages',
      items: sampleItems,
      onselect,
    })

    const tree = screen.getByRole('tree', { name: 'Pages' })
    const overview = screen.getByRole('treeitem', { name: 'Overview' })
    const guides = screen.getByRole('treeitem', { name: 'Guides' })
    const changelog = screen.getByRole('treeitem', { name: 'Changelog' })

    expect(overview.getAttribute('tabindex')).toBe('0')
    overview.focus()

    // Down moves to Guides
    await fireEvent.keyDown(overview, { key: 'ArrowDown' })
    await tick()
    expect(document.activeElement).toBe(guides)
    expect(guides.getAttribute('tabindex')).toBe('0')
    expect(overview.getAttribute('tabindex')).toBe('-1')

    // Right on collapsed Guides expands it, keeping focus on Guides
    await fireEvent.keyDown(guides, { key: 'ArrowRight' })
    await tick()
    expect(guides.getAttribute('aria-expanded')).toBe('true')
    expect(document.activeElement).toBe(guides)

    const setup = screen.getByRole('treeitem', { name: 'Local setup' })
    const deploy = screen.getByRole('treeitem', { name: 'Deploy' })

    // Right on expanded Guides moves to first child (Local setup)
    await fireEvent.keyDown(guides, { key: 'ArrowRight' })
    await tick()
    expect(document.activeElement).toBe(setup)

    // Right expands Local setup, then Right moves to Windows notes
    await fireEvent.keyDown(setup, { key: 'ArrowRight' })
    await tick()
    expect(setup.getAttribute('aria-expanded')).toBe('true')
    await fireEvent.keyDown(setup, { key: 'ArrowRight' })
    await tick()
    const windows = screen.getByRole('treeitem', { name: 'Windows notes' })
    expect(document.activeElement).toBe(windows)

    // Left on leaf Windows notes moves to parent Local setup
    await fireEvent.keyDown(windows, { key: 'ArrowLeft' })
    await tick()
    expect(document.activeElement).toBe(setup)

    // Left on expanded Local setup collapses it
    await fireEvent.keyDown(setup, { key: 'ArrowLeft' })
    await tick()
    expect(setup.getAttribute('aria-expanded')).toBe('false')
    expect(document.activeElement).toBe(setup)
    expect(screen.queryByRole('treeitem', { name: 'Windows notes' })).toBeNull()

    // Left on collapsed Local setup moves to parent Guides
    await fireEvent.keyDown(setup, { key: 'ArrowLeft' })
    await tick()
    expect(document.activeElement).toBe(guides)

    // End moves to last visible item (Changelog)
    await fireEvent.keyDown(guides, { key: 'End' })
    await tick()
    expect(document.activeElement).toBe(changelog)

    // Up moves to Deploy
    await fireEvent.keyDown(changelog, { key: 'ArrowUp' })
    await tick()
    expect(document.activeElement).toBe(deploy)

    // Enter activates Deploy
    await fireEvent.keyDown(deploy, { key: 'Enter' })
    await tick()
    expect(deploy.getAttribute('aria-selected')).toBe('true')
    expect(onselect).toHaveBeenCalledTimes(1)
    expect(onselect.mock.calls[0][0].id).toBe('deploy')

    // Home moves to first item (Overview)
    await fireEvent.keyDown(deploy, { key: 'Home' })
    await tick()
    expect(document.activeElement).toBe(overview)

    // Still exactly one tab stop in the entire tree
    expect(tree.querySelectorAll('[tabindex="0"]')).toHaveLength(1)
  })

  it('toggles expansion via chevron click without firing onselect, and selects on row click', async () => {
    const onselect = vi.fn()
    render(Tree, {
      label: 'Pages',
      items: sampleItems,
      onselect,
    })

    const guides = screen.getByRole('treeitem', { name: 'Guides' })
    const toggle = guides.querySelector('button.toggle')
    const chevron = guides.querySelector('.chevron')

    expect(chevron.hasAttribute('data-expanded')).toBe(false)
    await fireEvent.click(toggle)
    await tick()

    expect(guides.getAttribute('aria-expanded')).toBe('true')
    expect(chevron.getAttribute('data-expanded')).toBe('true')
    expect(onselect).not.toHaveBeenCalled()

    const deploy = screen.getByRole('treeitem', { name: 'Deploy' })
    await fireEvent.click(deploy)
    await tick()
    expect(deploy.getAttribute('aria-selected')).toBe('true')
    expect(onselect).toHaveBeenCalledTimes(1)
    expect(onselect.mock.calls[0][0].id).toBe('deploy')
  })
})
