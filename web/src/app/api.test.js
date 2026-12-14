import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest'
import { api } from './api.js'

function jsonResponse(status, body) {
  return new Response(body === undefined ? null : JSON.stringify(body), {
    status,
    headers: { 'Content-Type': 'application/json' },
  })
}

describe('api', () => {
  const originalFetch = globalThis.fetch

  beforeEach(() => {
    globalThis.fetch = vi.fn()
  })

  afterEach(() => {
    globalThis.fetch = originalFetch
  })

  it('maps a 200 JSON response to { ok: true, data }', async () => {
    globalThis.fetch.mockResolvedValueOnce(jsonResponse(200, { id: 'p1', title: 'Home' }))

    const res = await api('/api/pages/p1')

    expect(res).toEqual({ ok: true, data: { id: 'p1', title: 'Home' } })
    expect(globalThis.fetch).toHaveBeenCalledWith(
      '/api/pages/p1',
      expect.objectContaining({ method: 'GET' }),
    )
  })

  it('maps a 409 error body to code, message, and current without throwing', async () => {
    const current = { version: 4, title: 'Updated elsewhere' }
    globalThis.fetch.mockResolvedValueOnce(
      jsonResponse(409, { code: 'conflict', message: 'Version mismatch', current }),
    )

    const res = await api.post('/api/pages/p1', { title: 'Mine', version: 3 })

    expect(res).toEqual({
      ok: false,
      status: 409,
      code: 'conflict',
      message: 'Version mismatch',
      current,
    })
  })

  it('maps a 404 error body to status, code, and message without throwing', async () => {
    globalThis.fetch.mockResolvedValueOnce(
      jsonResponse(404, { code: 'not_found', message: 'Page not found' }),
    )

    const res = await api('/api/pages/missing')

    expect(res).toEqual({
      ok: false,
      status: 404,
      code: 'not_found',
      message: 'Page not found',
    })
  })

  it('maps a fetch rejection to status 0 and code "network"', async () => {
    globalThis.fetch.mockRejectedValueOnce(new TypeError('Failed to fetch'))

    const res = await api('/api/pages/p1')

    expect(res).toEqual({
      ok: false,
      status: 0,
      code: 'network',
      message: 'Failed to fetch',
    })
  })

  it('sends X-Requested-With: tributary on non-GET requests and JSON-encodes body', async () => {
    globalThis.fetch.mockResolvedValueOnce(jsonResponse(200, { saved: true }))

    await api.post('/api/pages', { title: 'New page' })

    const [url, init] = globalThis.fetch.mock.calls[0]
    expect(url).toBe('/api/pages')
    expect(init.method).toBe('POST')
    expect(init.headers['X-Requested-With']).toBe('tributary')
    expect(init.headers['Content-Type']).toBe('application/json')
    expect(init.body).toBe(JSON.stringify({ title: 'New page' }))
  })
})
