import { describe, it, expect, vi } from 'vitest'
import { render, screen, fireEvent, within } from '@testing-library/svelte'
import AuditFilters from './AuditFilters.svelte'
import AuditTable from './AuditTable.svelte'
import AuditLogPanel from './AuditLogPanel.svelte'
import { narrow } from '../app/viewport.svelte.js'

const sampleEvents = [
  {
    id: 2,
    at: 1734200000,
    action: 'space.updated',
    actor: { username: 'alice', display_name: 'Alice Admin', via: 'web' },
    space: { key: 'eng', name: 'Engineering' },
    target: { type: 'space', id: 1, label: 'eng' },
    detail: {
      key: 'eng',
      before: { name: 'Eng', description: '' },
      after: { name: 'Engineering', description: 'Docs' },
    },
    ip: '198.51.100.7',
  },
  {
    id: 1,
    at: 1734190000,
    action: 'user.created',
    actor: { username: null, display_name: 'Command line', via: 'cli' },
    space: null,
    target: { type: 'user', id: 2, label: 'bob' },
    detail: { username: 'bob', site_admin: false },
    ip: 'Local',
  },
]

describe('AuditTable', () => {
  it('renders columns with data-label for phone stacking, CLI Local, and space column toggle', () => {
    const first = render(AuditTable, { props: { events: sampleEvents, showSpace: true } })
    const headers = screen.getAllByRole('columnheader').map((h) => h.textContent)
    expect(headers).toEqual(['When', 'Actor', 'Event', 'Space', 'Target', 'Change', 'IP address'])
    expect(screen.getByText('Alice Admin')).toBeTruthy()
    expect(screen.getByText('Command line')).toBeTruthy()
    expect(screen.getByText('Local')).toBeTruthy()
    expect(screen.getByText('198.51.100.7').closest('td').getAttribute('data-label')).toBe('IP address')
    first.unmount()

    render(AuditTable, { props: { events: [sampleEvents[0]], showSpace: false } })
    expect(screen.getAllByRole('columnheader').map((h) => h.textContent)).toEqual([
      'When',
      'Actor',
      'Event',
      'Target',
      'Change',
      'IP address',
    ])
  })

  it('shows nothing, not the word None, where a cell has no value', () => {
    render(AuditTable, {
      props: { events: [{ id: 9, at: 1734200000, action: 'user.signin_link_created', actor: null, space: null, target: null, detail: {}, ip: null }] },
    })
    expect(screen.queryByText('None')).toBeNull()
    const cells = screen.getAllByText('none')
    expect(cells.map((c) => c.closest('td').getAttribute('data-label'))).toEqual(['Space', 'Target', 'Change', 'IP address'])
    expect(cells.every((c) => c.classList.contains('sr-only'))).toBe(true)
  })

  it('renders AgentMarker with client line for API key actors', () => {
    render(AuditTable, {
      props: {
        events: [
          {
            id: 3,
            at: 1734200100,
            action: 'page.updated',
            actor: {
              username: 'alice',
              display_name: 'Alice Admin',
              via: 'Claude Code',
              client: 'claude-code 2.1.4',
            },
            space: { key: 'eng', name: 'Engineering' },
            target: { type: 'page', id: 7, label: 'Runbook' },
            detail: {},
            ip: '198.51.100.7',
          },
        ],
        showSpace: true,
      },
    })
    const btn = screen.getByRole('button', {
      name: "Made by Claude Code with Alice Admin's API key. Agent: claude-code 2.1.4, as it named itself.",
    })
    expect(btn).toBeTruthy()
    expect(btn.nextElementSibling.textContent).toContain('Agent: claude-code 2.1.4, as it named itself.')
  })

  it('expands a row to show before and after values and collapses on second click', async () => {
    render(AuditTable, { props: { events: sampleEvents, showSpace: true } })

    const toggle = screen.getByRole('button', { name: /Space updated/ })
    expect(toggle.getAttribute('aria-expanded')).toBe('false')
    expect(screen.queryByRole('table', { name: 'Before and after values' })).toBeNull()

    await fireEvent.click(toggle)
    expect(toggle.getAttribute('aria-expanded')).toBe('true')
    const diff = screen.getByRole('table', { name: 'Before and after values' })
    expect(within(diff).getByText('name')).toBeTruthy()
    expect(within(diff).getByText(/Eng$/)).toBeTruthy()
    expect(within(diff).getByText(/Engineering$/)).toBeTruthy()
    expect(within(diff).getByText('description')).toBeTruthy()

    await fireEvent.click(toggle)
    expect(toggle.getAttribute('aria-expanded')).toBe('false')
    expect(screen.queryByRole('table', { name: 'Before and after values' })).toBeNull()
  })
})

describe('AuditFilters', () => {
  it('shows Space filter only when showSpace is true and fires clear callback', async () => {
    const onclear = vi.fn()
    const first = render(AuditFilters, {
      props: {
        spaces: [{ key: 'eng', name: 'Engineering' }],
        showSpace: true,
        hasFilters: true,
        onclear,
      },
    })
    expect(screen.getByLabelText('Event')).toBeTruthy()
    expect(screen.getByLabelText('Actor')).toBeTruthy()
    expect(screen.getByLabelText('Space')).toBeTruthy()
    expect(screen.getByLabelText('From')).toBeTruthy()
    expect(screen.getByLabelText('To')).toBeTruthy()

    await fireEvent.click(screen.getByRole('button', { name: 'Clear filters' }))
    expect(onclear).toHaveBeenCalledTimes(1)
    first.unmount()

    render(AuditFilters, {
      props: {
        showSpace: false,
        hasFilters: false,
      },
    })
    expect(screen.queryByLabelText('Space')).toBeNull()
    expect(screen.queryByRole('button', { name: 'Clear filters' })).toBeNull()
  })
})

describe('AuditTable site events', () => {
  it('reads a backup and a restore in plain words, with the folder', () => {
    const site = (id, action) => ({
      id,
      at: 1734200000 + id,
      action,
      actor: { username: null, display_name: 'Command line', via: 'cli' },
      space: null,
      target: null,
      detail: { dir: '/backups/nightly' },
      ip: 'Local',
    })
    render(AuditTable, { props: { events: [site(4, 'site.restored'), site(3, 'site.backed_up')], showSpace: true } })
    expect(screen.getByText('Backup made')).toBeTruthy()
    expect(screen.getByText('Backup restored')).toBeTruthy()
    expect(screen.getByText('Backed up to /backups/nightly')).toBeTruthy()
    expect(screen.getByText('Restored from /backups/nightly')).toBeTruthy()
  })
})

describe('AuditLogPanel on a phone', () => {
  it('puts the filter fields behind the Filters button (DESIGN 7.1 P13)', async () => {
    narrow.on = true
    globalThis.fetch = vi.fn(async () => new Response(JSON.stringify({ events: [], next_cursor: null }), { status: 200, headers: { 'Content-Type': 'application/json' } }))
    try {
      render(AuditLogPanel, { endpoint: '/api/admin/audit' })
      const button = await screen.findByRole('button', { name: 'Filters' })
      expect(screen.queryByLabelText('Event')).toBeNull()
      await fireEvent.click(button)
      expect(await screen.findByLabelText('Event')).toBeTruthy()
    } finally {
      narrow.on = false
    }
  })
})
