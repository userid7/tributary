import { describe, it, expect } from 'vitest'
import { matchPages } from './pageLinks.js'

const pages = [
  { id: 1, title: 'Release notes' },
  { id: 2, title: 'Runbooks' },
  { id: 3, title: 'Review checklist' },
  { id: 4, title: 'Pre-review steps' },
  { id: 5, title: 'Plans [draft]' },
  { id: 6, title: 'Q3 | Q4 #goals' },
  { id: 7, title: 'Onboarding' },
]

describe('matchPages', () => {
  it('lists the pages that start with the typed text first, then those that contain it', () => {
    expect(matchPages(pages, 'rev').map((p) => p.title)).toEqual(['Review checklist', 'Pre-review steps'])
    expect(matchPages(pages, 'RE').map((p) => p.title)).toEqual(['Release notes', 'Review checklist', 'Pre-review steps'])
  })

  it('shows pages in title order when nothing is typed, at most eight', () => {
    const many = Array.from({ length: 12 }, (_, i) => ({ id: i, title: `Page ${String.fromCharCode(65 + i)}` }))
    const rows = matchPages(many, '')
    expect(rows).toHaveLength(8)
    expect(rows[0].title).toBe('Page A')
  })

  it('leaves out titles that a [[link]] cannot hold', () => {
    expect(matchPages(pages, 'plans')).toEqual([])
    expect(matchPages(pages, 'q3')).toEqual([])
  })

  it('finds nothing for text that matches no title', () => {
    expect(matchPages(pages, 'zzz')).toEqual([])
  })
})
