import { describe, it, expect, vi } from 'vitest'
import { render, screen, fireEvent, within } from '@testing-library/svelte'
import RightRail from './RightRail.svelte'
import OnThisPage from './OnThisPage.svelte'
import LinkedFrom from './LinkedFrom.svelte'

const sampleHeadings = [
  { level: 1, text: 'Page title', id: 'page-title' },
  { level: 2, text: 'Overview', id: 'overview' },
  { level: 3, text: 'Prerequisites', id: 'prerequisites' },
  { level: 4, text: 'Too deep', id: 'too-deep' },
  { level: 2, text: 'Rollback', id: 'rollback' },
]

const sampleBacklinks = [
  { id: 12, space_key: 'eng', title: 'Runbook', slug: 'runbook' },
  { id: 19, space_key: 'ops', title: 'On-call rota', slug: 'on-call-rota' },
]

describe('OnThisPage', () => {
  it('renders only h2 and h3 headings with anchor links and marks the active heading', async () => {
    const onselect = vi.fn()
    render(OnThisPage, {
      headings: sampleHeadings,
      activeId: 'overview',
      label: 'On this page',
      onselect,
    })

    const nav = screen.getByRole('navigation', { name: 'On this page' })
    const links = within(nav).getAllByRole('link')
    expect(links.map((a) => a.textContent)).toEqual(['Overview', 'Prerequisites', 'Rollback'])
    expect(links.map((a) => a.getAttribute('href'))).toEqual([
      '#overview',
      '#prerequisites',
      '#rollback',
    ])

    expect(within(nav).queryByRole('link', { name: 'Page title' })).toBeNull()
    expect(within(nav).queryByRole('link', { name: 'Too deep' })).toBeNull()

    expect(links[0].getAttribute('aria-current')).toBe('location')
    expect(links[1].getAttribute('aria-current')).toBeNull()
    expect(links[1].closest('li')?.getAttribute('data-level')).toBe('3')

    await fireEvent.click(links[2])
    expect(onselect).toHaveBeenCalledWith('rollback')
  })

  it('hides when there are no h2 or h3 headings', () => {
    const { container } = render(OnThisPage, {
      headings: [{ level: 1, text: 'Only h1', id: 'only-h1' }],
      label: 'On this page',
    })
    expect(container.querySelector('nav')).toBeNull()
  })
})

describe('LinkedFrom', () => {
  it('renders links to visible backlink pages and labels cross-space sources', () => {
    render(LinkedFrom, {
      pages: sampleBacklinks,
      currentSpaceKey: 'eng',
      label: 'Linked from',
      countLabel: (n) => (n === 1 ? '1 page links here' : `${n} pages link here`),
    })

    const nav = screen.getByRole('navigation', { name: 'Linked from' })
    expect(within(nav).getByText('2 pages link here')).toBeTruthy()
    const runbook = within(nav).getByRole('link', { name: 'Runbook' })
    expect(runbook.getAttribute('href')).toBe('/s/eng/p/12-runbook')
    const rota = within(nav).getByRole('link', { name: /On-call rota/ })
    expect(rota.getAttribute('href')).toBe('/s/ops/p/19-on-call-rota')
    expect(within(nav).getByText('ops')).toBeTruthy()
  })

  it('hides when empty', () => {
    const { container } = render(LinkedFrom, {
      pages: [],
      currentSpaceKey: 'eng',
      label: 'Linked from',
      countLabel: () => '',
    })
    expect(container.querySelector('nav')).toBeNull()
  })
})

describe('RightRail', () => {
  it('renders both sections when headings and backlinks exist and hides when both are empty', () => {
    const { rerender, container } = render(RightRail, {
      headings: sampleHeadings,
      linkedFrom: sampleBacklinks,
      currentSpaceKey: 'eng',
    })

    expect(screen.getByRole('complementary', { name: 'Page navigation and backlinks' })).toBeTruthy()
    expect(screen.getByRole('navigation', { name: 'On this page' })).toBeTruthy()
    expect(screen.getByRole('navigation', { name: 'Linked from' })).toBeTruthy()

    rerender({
      headings: [],
      linkedFrom: [],
      currentSpaceKey: 'eng',
    })
    expect(container.querySelector('aside')).toBeNull()
  })
})
