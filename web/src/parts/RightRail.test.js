import { describe, it, expect, vi } from 'vitest'
import { render, screen, fireEvent, within } from '@testing-library/svelte'
import RightRail from './RightRail.svelte'
import OnThisPage from './OnThisPage.svelte'
import LinkedFrom from './LinkedFrom.svelte'
import MentionedIn from './MentionedIn.svelte'
import MentionedInShowcase from '../dev/showcase/MentionedInShowcase.svelte'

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
      mentionedIn: [],
      currentSpaceKey: 'eng',
    })
    expect(container.querySelector('aside')).toBeNull()
  })

  it('renders Mentioned in under Linked from when present', () => {
    render(RightRail, {
      headings: sampleHeadings,
      linkedFrom: sampleBacklinks,
      mentionedIn: [{ id: 31, space_key: 'ops', title: 'Incident checklist', slug: 'incident-checklist' }],
      currentSpaceKey: 'eng',
      canEdit: true,
    })

    const navs = screen.getAllByRole('navigation')
    expect(navs.map((n) => n.getAttribute('aria-label'))).toEqual([
      'On this page',
      'Linked from',
      'Mentioned in',
    ])
    const mentioned = screen.getByRole('navigation', { name: 'Mentioned in' })
    expect(within(mentioned).getByText('ops')).toBeTruthy()
    expect(within(mentioned).getByRole('button', { name: 'Link it' })).toBeTruthy()
  })

  it('renders Attachments list in the rail when files are present', () => {
    render(RightRail, {
      headings: [],
      linkedFrom: [],
      mentionedIn: [],
      attachments: [
        { id: 1, filename: 'plan.pdf', size: 2516582, url: '/files/abc/plan.pdf' },
      ],
      currentSpaceKey: 'eng',
    })

    const nav = screen.getByRole('navigation', { name: 'Attachments' })
    expect(within(nav).getByText('1 file')).toBeTruthy()
    const link = within(nav).getByRole('link', { name: /plan\.pdf/ })
    expect(link.getAttribute('href')).toBe('/files/abc/plan.pdf')
    expect(within(nav).getByText('2.4 MB')).toBeTruthy()
  })
})

describe('MentionedIn', () => {
  const sampleMentions = [
    { id: 14, space_key: 'eng', title: 'Checklist', slug: 'checklist' },
    { id: 22, space_key: 'ops', title: 'On-call rota', slug: 'on-call-rota' },
  ]

  it('hides when empty and without error', () => {
    const { container } = render(MentionedIn, {
      pages: [],
      currentSpaceKey: 'eng',
      label: 'Mentioned in',
      countLabel: () => '',
    })
    expect(container.querySelector('nav')).toBeNull()
  })

  it('shows Link it buttons only when canLink is true and fires onlink', async () => {
    const onlink = vi.fn()
    const { rerender } = render(MentionedIn, {
      pages: sampleMentions,
      currentSpaceKey: 'eng',
      label: 'Mentioned in',
      countLabel: (n) => (n === 1 ? '1 page mentions this' : `${n} pages mention this`),
      canLink: false,
      linkLabel: 'Link it',
      linkingLabel: 'Linking…',
      onlink,
    })

    const nav = screen.getByRole('navigation', { name: 'Mentioned in' })
    expect(within(nav).getByText('2 pages mention this')).toBeTruthy()
    expect(within(nav).queryByRole('button', { name: 'Link it' })).toBeNull()
    expect(within(nav).getByText('ops')).toBeTruthy()

    await rerender({
      pages: sampleMentions,
      currentSpaceKey: 'eng',
      label: 'Mentioned in',
      countLabel: (n) => (n === 1 ? '1 page mentions this' : `${n} pages mention this`),
      canLink: true,
      linkLabel: 'Link it',
      linkingLabel: 'Linking…',
      onlink,
    })
    const buttons = within(nav).getAllByRole('button', { name: 'Link it' })
    expect(buttons).toHaveLength(2)
    await fireEvent.click(buttons[0])
    expect(onlink).toHaveBeenCalledWith(sampleMentions[0])
  })

  it('shows busy state on the active row and error alert when linking fails', () => {
    render(MentionedIn, {
      pages: sampleMentions,
      currentSpaceKey: 'eng',
      label: 'Mentioned in',
      countLabel: (n) => `${n} pages mention this`,
      canLink: true,
      linkLabel: 'Link it',
      linkingLabel: 'Linking…',
      busyId: 14,
      errorTitle: "Couldn't link mention.",
      error: 'Check your connection and try again.',
    })

    const nav = screen.getByRole('navigation', { name: 'Mentioned in' })
    const linkingBtn = within(nav).getByRole('button', { name: 'Linking…' })
    expect(linkingBtn.disabled).toBe(true)
    expect(linkingBtn.getAttribute('aria-busy')).toBe('true')
    const otherBtn = within(nav).getByRole('button', { name: 'Link it' })
    expect(otherBtn.disabled).toBe(true)
    expect(within(nav).getByRole('alert').textContent).toContain("Couldn't link mention.")
  })
})

describe('MentionedInShowcase', () => {
  it('renders none, some, Link it busy, and error states', () => {
    render(MentionedInShowcase)
    expect(screen.getByRole('heading', { name: 'None (hidden when empty)' })).toBeTruthy()
    expect(screen.getByRole('heading', { name: 'Some (editor, interactive Link it)' })).toBeTruthy()
    expect(screen.getByRole('heading', { name: 'Link it busy' })).toBeTruthy()
    expect(screen.getByRole('heading', { name: 'Error' })).toBeTruthy()
    expect(screen.getByRole('button', { name: 'Linking…' })).toBeTruthy()
    expect(screen.getByRole('alert').textContent).toContain("Couldn't link mention.")
  })
})
