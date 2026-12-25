// Review2 n7: a ticket looks like a ticket in recent changes and search results.
import { describe, it, expect } from 'vitest'
import { render, screen } from '@testing-library/svelte'
import RecentChanges from './RecentChanges.svelte'
import SearchResult from './SearchResult.svelte'

const now = Math.floor(Date.now() / 1000)
const page = { page_id: 4, slug: 'runbook', title: 'Runbook', space_key: 'eng', space_name: 'Engineering', version: 2, actor: 'Alex', via: null, at: now - 60, summary: '', ticket: null }
const ticket = { page_id: 9, slug: 'fix-login', title: 'Fix login', space_key: 'eng', space_name: 'Engineering', version: 1, actor: 'Alex', via: null, at: now - 90, summary: '', ticket: { key: 'ENG-7', number: 7, type: 'bug' } }

describe('recent changes', () => {
  it('shows the type icon and key before a ticket title and links to the ticket screen', () => {
    render(RecentChanges, { changes: [ticket, { ...page, actor: 'Bayu' }], nowSec: now }) // another actor, so the two rows do not fold
    const link = screen.getByRole('link', { name: 'Fix login' })
    expect(link.getAttribute('href')).toBe('/s/eng/t/7')
    expect(screen.getByText('ENG-7')).toBeTruthy()
    expect(screen.getByRole('img', { name: 'Bug' })).toBeTruthy()
  })

  it('keeps a page row as it was: no key, page link', () => {
    render(RecentChanges, { changes: [page], nowSec: now })
    expect(screen.getByRole('link', { name: 'Runbook' }).getAttribute('href')).toBe('/s/eng/p/4-runbook')
    expect(screen.queryByRole('img')).toBeNull()
  })
})

describe('search result', () => {
  const result = (extra) => ({
    id: 9,
    slug: 'fix-login',
    title: 'Fix login',
    title_ranges: [],
    space: { key: 'eng', name: 'Engineering' },
    snippet: { text: 'Users cannot sign in', ranges: [] },
    version: 1,
    updated_by: 'Alex',
    updated_via: null,
    updated_at: now - 60,
    ...extra,
  })

  it('shows the key and type icon before a ticket title and opens /s/<space>/t/<n>', () => {
    render(SearchResult, { result: result({ ticket: { key: 'ENG-7', number: 7, type: 'story' } }), createdPrefix: 'Created by', editedPrefix: 'Edited by' })
    expect(screen.getByRole('link', { name: 'Fix login' }).getAttribute('href')).toBe('/s/eng/t/7')
    expect(screen.getByText('ENG-7')).toBeTruthy()
    expect(screen.getByRole('img', { name: 'Story' })).toBeTruthy()
  })

  it('leaves a page result with the page link and no key', () => {
    render(SearchResult, { result: result({ ticket: null }), createdPrefix: 'Created by', editedPrefix: 'Edited by' })
    expect(screen.getByRole('link', { name: 'Fix login' }).getAttribute('href')).toBe('/s/eng/p/9-fix-login')
    expect(screen.queryByRole('img')).toBeNull()
  })
})
