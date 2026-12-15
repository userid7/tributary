import { describe, it, expect, beforeEach, vi } from 'vitest'
import {
  nestPages,
  ancestorsOf,
  topLevelPages,
  treeState,
  loadTree,
  refreshTree,
  invalidateTree,
  clearTreeCache,
} from './spaceTree.svelte.js'
import { session } from './session.svelte.js'

const json = (status, body) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })

const flat = [
  { id: 1, parent_id: null, title: 'Guides', slug: 'guides', position: 0 },
  { id: 2, parent_id: null, title: 'Notes', slug: 'notes', position: 1 },
  { id: 3, parent_id: 1, title: 'Setup', slug: 'setup', position: 0 },
  { id: 4, parent_id: 3, title: 'Windows', slug: 'windows', position: 0 },
]

describe('nestPages and ancestorsOf', () => {
  it('nests flat nodes into Tree items with /s/:key/p/:id-slug hrefs', () => {
    const items = nestPages('eng', flat)
    expect(items).toEqual([
      {
        id: 1,
        label: 'Guides',
        href: '/s/eng/p/1-guides',
        children: [
          {
            id: 3,
            label: 'Setup',
            href: '/s/eng/p/3-setup',
            children: [
              {
                id: 4,
                label: 'Windows',
                href: '/s/eng/p/4-windows',
              },
            ],
          },
        ],
      },
      {
        id: 2,
        label: 'Notes',
        href: '/s/eng/p/2-notes',
      },
    ])
  })

  it('finds all ancestors of a deeply nested page, top-most first', () => {
    expect(ancestorsOf(flat, 4)).toEqual([1, 3])
    expect(ancestorsOf(flat, 1)).toEqual([])
    expect(ancestorsOf(flat, 999)).toEqual([])
  })

  it('summarises top-level pages with child counts', () => {
    expect(topLevelPages(flat)).toEqual([
      { id: 1, title: 'Guides', slug: 'guides', childCount: 1 },
      { id: 2, title: 'Notes', slug: 'notes', childCount: 0 },
    ])
  })
})

describe('spaceTree cache', () => {
  beforeEach(() => {
    clearTreeCache()
    session.status = 'in'
    session.user = { username: 'alice', display_name: 'Alice' }
  })

  it('loads once per space key and reuses the cached tree across calls', async () => {
    globalThis.fetch = vi.fn(async () => json(200, { pages: flat }))
    await loadTree('eng')
    await loadTree('eng')
    expect(globalThis.fetch).toHaveBeenCalledTimes(1)
    expect(globalThis.fetch).toHaveBeenCalledWith('/api/spaces/eng/tree', expect.any(Object))
    expect(treeState('eng')).toEqual({ status: 'ready', pages: flat })
  })

  it('refreshes after invalidation or refreshTree', async () => {
    let calls = 0
    globalThis.fetch = vi.fn(async () => {
      calls += 1
      return json(200, { pages: calls === 1 ? flat.slice(0, 2) : flat })
    })
    await loadTree('eng')
    expect(treeState('eng').pages).toHaveLength(2)

    invalidateTree('eng')
    await loadTree('eng')
    expect(treeState('eng').pages).toHaveLength(4)

    await refreshTree('eng')
    expect(globalThis.fetch).toHaveBeenCalledTimes(3)
  })

  it('maps 404 to missing and server errors to error without caching failures', async () => {
    globalThis.fetch = vi.fn(async () => json(404, { code: 'not_found' }))
    await loadTree('secret')
    expect(treeState('secret')).toEqual({ status: 'missing', pages: [] })

    globalThis.fetch = vi.fn(async () => json(500, { code: 'storage' }))
    await loadTree('eng')
    expect(treeState('eng')).toEqual({ status: 'error', pages: [] })

    globalThis.fetch = vi.fn(async () => json(200, { pages: flat }))
    await loadTree('eng')
    expect(treeState('eng').status).toBe('ready')
  })
})
