import { describe, it, expect, beforeEach, vi } from 'vitest'
import { render, screen, fireEvent, waitFor } from '@testing-library/svelte'
import App from '../App.svelte'
import { route } from '../app/router.svelte.js'
import { session } from '../app/session.svelte.js'
import { clearTreeCache } from '../app/spaceTree.svelte.js'
import { clearToasts } from '../ui/toast.svelte.js'

const json = (status, body) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })
const user = { id: 2, username: 'bob', display_name: 'Bob', is_site_admin: false }

function visit(path) {
  history.replaceState(null, '', path)
  route.path = location.pathname
}

function as(handler) {
  session.status = 'in'
  session.user = user
  globalThis.fetch = vi.fn(async (url, init) => (url === '/api/me' ? json(200, { user }) : handler(url, init)) ?? json(404, { code: 'not_found', message: 'x' }))
}

const page = (over = {}) => ({
  id: 7,
  space_key: 'eng',
  parent_id: null,
  title: 'Deploys',
  slug: 'deploys',
  version: 4,
  markdown: 'Hello',
  html: '<p>Hello world</p>',
  role: 'editor',
  template: false,
  breadcrumbs: [],
  updated_by: 'Alice',
  updated_at: 1798156800,
  headings: [],
  linked_from: [],
  mentioned_in: [],
  ...over,
})

const openMore = async () => {
  await fireEvent.click(await screen.findByRole('button', { name: 'More' }))
}

describe('Page More menu: templates, download and print', () => {
  beforeEach(() => {
    clearTreeCache()
    clearToasts()
    visit('/s/eng/p/7-deploys')
  })

  it('Download Markdown is a link to the markdown route; viewers get no template item', async () => {
    as((url) => (url === '/api/spaces/eng/pages/7' ? json(200, { page: page({ role: 'viewer' }) }) : undefined))
    render(App)
    await openMore()
    const link = await screen.findByRole('menuitem', { name: 'Download Markdown' })
    expect(link.getAttribute('href')).toBe('/api/spaces/eng/pages/7/markdown')
    expect(link.hasAttribute('download')).toBe(true)
    expect(screen.getByRole('menuitem', { name: 'Print or save as PDF' })).toBeTruthy()
    expect(screen.queryByRole('menuitem', { name: 'Use as a template' })).toBeNull()
  })

  it('an editor marks the page as a template and unmarks it', async () => {
    let put
    as((url, init) => {
      if (url === '/api/spaces/eng/pages/7' && init?.method !== 'PUT') return json(200, { page: page() })
      if (url === '/api/spaces/eng/pages/7/template' && init?.method === 'PUT') {
        put = JSON.parse(init.body)
        return json(200, { page: page({ template: put.template }) })
      }
    })
    render(App)
    await openMore()
    await fireEvent.click(await screen.findByRole('menuitem', { name: 'Use as a template' }))
    expect(await screen.findByText('Deploys is now a template. It shows under Start from on New page.')).toBeTruthy()
    expect(put).toEqual({ template: true })
    await openMore()
    await fireEvent.click(await screen.findByRole('menuitem', { name: 'Stop using as a template' }))
    expect(await screen.findByText('Deploys is no longer a template.')).toBeTruthy()
    expect(put).toEqual({ template: false })
  })

  it('a refused change says so and the item stays', async () => {
    as((url, init) => {
      if (url === '/api/spaces/eng/pages/7' && init?.method !== 'PUT') return json(200, { page: page() })
      if (init?.method === 'PUT') return json(403, { code: 'forbidden', message: 'no' })
    })
    render(App)
    await openMore()
    await fireEvent.click(await screen.findByRole('menuitem', { name: 'Use as a template' }))
    expect(await screen.findByText(/Couldn't change the template setting/)).toBeTruthy()
    await openMore()
    expect(screen.getByRole('menuitem', { name: 'Use as a template' })).toBeTruthy()
  })

  it('Print opens the print dialog, and the print line (version and date) exists only while printing', async () => {
    as((url) => (url === '/api/spaces/eng/pages/7' ? json(200, { page: page() }) : undefined))
    const print = vi.fn()
    vi.stubGlobal('print', print)
    render(App)
    await openMore()
    await fireEvent.click(await screen.findByRole('menuitem', { name: 'Print or save as PDF' }))
    expect(print).toHaveBeenCalledTimes(1)
    expect(document.querySelector('.print-meta')).toBeNull()
    window.dispatchEvent(new Event('beforeprint'))
    await waitFor(() => expect(document.querySelector('.print-meta')?.textContent).toBe('Version 4, last updated 25 December 2026'))
    window.dispatchEvent(new Event('afterprint'))
    expect(document.querySelector('.print-meta')).toBeNull()
    vi.unstubAllGlobals()
  })
})

describe('Template label in the page tree', () => {
  it('a template page carries the label in the tree, an ordinary one does not', async () => {
    visit('/s/eng/p/7-deploys')
    clearTreeCache()
    as((url) => {
      if (url === '/api/spaces/eng/pages/7') return json(200, { page: page() })
      if (url === '/api/spaces/eng/tree') {
        return json(200, { pages: [
          { id: 7, parent_id: null, title: 'Deploys', slug: 'deploys', position: 0, template: false },
          { id: 8, parent_id: null, title: 'Weekly sync', slug: 'weekly-sync', position: 1, template: true },
        ] })
      }
    })
    render(App)
    const row = await screen.findByRole('treeitem', { name: 'Weekly sync Template' })
    expect(row.textContent).toContain('Template')
    expect(screen.getByRole('treeitem', { name: 'Deploys' }).textContent).not.toContain('Template')
  })
})

describe('Print stylesheet', () => {
  it('hides the chrome, shows the title, the version line and the content, and prints light', async () => {
    const { readFileSync } = await import('node:fs')
    const css = readFileSync('src/styles/print.css', 'utf8') // vitest runs from web/
    const print = css.slice(css.indexOf('@media print'))
    // Hidden: header, sidebar, breadcrumbs and the rest of the article head, actions, rail, comments, toasts.
    for (const hook of ['header.bar', '.space-shell > :not(main)', 'article.page > :not(.title-row):not(.content):not(.print-meta)', '.title-actions', '.rail-slot', '.toast']) {
      expect(print).toContain(hook)
    }
    expect(print).toContain('data-print-href')
    expect(print).toMatch(/pre-wrap/)
    expect(print).toMatch(/max-width: 100%/)
    // The version line only exists while printing, and the theme is forced light for the print and then put back.
    document.documentElement.dataset.theme = 'dark'
    visit('/s/eng/p/7-deploys')
    clearTreeCache()
    as((url) => (url === '/api/spaces/eng/pages/7' ? json(200, { page: page({ html: '<p>See <a href="/s/eng/p/3-x">that</a> and <a href="https://example.com/a">this</a>.</p>' }) }) : undefined))
    render(App)
    await screen.findByRole('heading', { name: 'Deploys' })
    await screen.findByRole('button', { name: 'More' })
    window.dispatchEvent(new Event('beforeprint'))
    expect(document.documentElement.dataset.theme).toBe('light')
    expect(document.querySelector('.content a[href="/s/eng/p/3-x"]').dataset.printHref).toBe(`${location.origin}/s/eng/p/3-x`)
    expect(document.querySelector('.content a[href^="https"]').dataset.printHref).toBe('https://example.com/a')
    window.dispatchEvent(new Event('afterprint'))
    expect(document.documentElement.dataset.theme).toBe('dark')
    expect(document.querySelector('[data-print-href]')).toBeNull()
    delete document.documentElement.dataset.theme
  })
})
