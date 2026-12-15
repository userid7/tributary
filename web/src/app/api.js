export async function api(path, options = {}) {
  const method = (options.method || 'GET').toUpperCase()
  const headers = {
    Accept: 'application/json',
    ...options.headers,
  }

  if (method !== 'GET' && method !== 'HEAD') {
    headers['X-Requested-With'] = 'tributary'
  }

  let body = options.body
  if (body !== undefined && !(body instanceof FormData) && typeof body !== 'string') {
    headers['Content-Type'] ??= 'application/json'
    body = JSON.stringify(body)
  }

  let res
  try {
    res = await fetch(path, { ...options, method, headers, body })
  } catch (err) {
    return {
      ok: false,
      status: 0,
      code: 'network',
      message: err?.message || 'Network request failed',
    }
  }

  let parsed = null
  try {
    const text = await res.text()
    if (text) parsed = JSON.parse(text)
  } catch {
    parsed = null
  }

  if (res.ok) {
    return { ok: true, data: parsed }
  }

  const error = {
    ok: false,
    status: res.status,
    code: parsed?.code || 'http_error',
    message: parsed?.message || res.statusText || `Request failed (${res.status})`,
  }
  if (parsed && parsed.current !== undefined) {
    error.current = parsed.current
  }
  if (res.status === 409 && parsed?.page) {
    error.conflict = parsed // the conflict screen reads the current page and the diffs from here
  }
  if (parsed && parsed.until !== undefined) {
    error.until = parsed.until
  }
  return error
}

api.get = (path, options) => api(path, { ...options, method: 'GET' })
api.post = (path, body, options) => api(path, { ...options, method: 'POST', body })
api.put = (path, body, options) => api(path, { ...options, method: 'PUT', body })
api.patch = (path, body, options) => api(path, { ...options, method: 'PATCH', body })
api.delete = (path, options) => api(path, { ...options, method: 'DELETE' })
