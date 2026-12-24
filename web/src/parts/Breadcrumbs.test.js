import { describe, it, expect, vi, beforeEach } from 'vitest'
import { render, screen, waitFor } from '@testing-library/svelte'
import Breadcrumbs from './Breadcrumbs.svelte'
import { clearTreeCache } from '../app/spaceTree.svelte.js'

const json = (body) => new Response(JSON.stringify(body), { status: 200, headers: { 'Content-Type': 'application/json' } })
const items = [{ label: 'eng', space: true, href: '/s/eng' }, { label: 'Tickets', href: '/s/eng/tickets' }, { label: 'ENG-4' }]

describe('Breadcrumbs', () => {
  beforeEach(() => clearTreeCache())

  it('shows the space name once it is known, not the key', async () => {
    globalThis.fetch = vi.fn(async () => json({ space: { key: 'eng', name: 'Engineering', role: 'editor' } }))
    render(Breadcrumbs, { items, label: 'Breadcrumbs' })
    const link = await screen.findByRole('link', { name: 'Engineering' })
    expect(link.getAttribute('href')).toBe('/s/eng')
    expect(screen.queryByText('eng')).toBeNull()
    expect(screen.getByText('ENG-4').getAttribute('aria-current')).toBe('page')
  })

  it('falls back to the key while the name loads or when it cannot', async () => {
    globalThis.fetch = vi.fn(async () => new Response('{}', { status: 500 }))
    render(Breadcrumbs, { items, label: 'Breadcrumbs' })
    await waitFor(() => expect(globalThis.fetch).toHaveBeenCalled())
    expect(screen.getByRole('link', { name: 'eng' })).toBeTruthy()
  })

  it('leaves ordinary crumbs alone and asks for no space', () => {
    globalThis.fetch = vi.fn()
    render(Breadcrumbs, { items: [{ label: 'Runbooks', href: '/x' }, { label: 'Deploys' }], label: 'Breadcrumbs' })
    expect(screen.getByRole('link', { name: 'Runbooks' })).toBeTruthy()
    expect(globalThis.fetch).not.toHaveBeenCalled()
  })
})
