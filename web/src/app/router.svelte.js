export const route = $state({ path: location.pathname, search: location.search, hash: location.hash })

// app/leave.js sets `hooks.ask(proceed, path, back)` while an editor holds unsaved text. It answers
// true when it opened "Leave without saving?" for a move to `path`, and will call `proceed` on Leave
// or put the address `back` on Keep editing.
export const hooks = {}

export function scrollToHash(hash = location.hash) {
  if (!hash || hash.length < 2) return false
  let id = hash.slice(1)
  try {
    id = decodeURIComponent(id)
  } catch {
    // keep raw id when percent-encoding is malformed
  }
  const target = document.getElementById(id)
  if (!target) return false
  target.scrollIntoView?.()
  return true
}

function normalize(path) {
  if (path.length > 1 && path.endsWith('/')) {
    return path.slice(0, -1)
  }
  return path
}

export function matchRoute(routes, path) {
  const target = normalize(path)
  for (const entry of routes) {
    const pattern = normalize(entry.path)
    if (pattern === target) {
      return { component: entry.component, params: {} }
    }
    const patParts = pattern.split('/')
    const pathParts = target.split('/')
    // A trailing `*` also matches the bare path and anything below it: `/s/:key/tickets/*`.
    const rest = patParts.at(-1) === '*'
    if (rest ? pathParts.length < patParts.length - 1 : patParts.length !== pathParts.length) continue

    const params = {}
    let matched = true
    for (let i = 0; i < patParts.length - (rest ? 1 : 0); i++) {
      if (patParts[i].startsWith(':')) {
        params[patParts[i].slice(1)] = decodeURIComponent(pathParts[i])
      } else if (patParts[i] !== pathParts[i]) {
        matched = false
        break
      }
    }
    if (matched) {
      return { component: entry.component, params }
    }
  }
  return null
}

export function go(to, { replace = false } = {}) {
  const url = new URL(to, location.origin)
  const next = url.pathname + url.search + url.hash
  const current = location.pathname + location.search + location.hash
  if (next === current && url.pathname === route.path) {
    if (url.hash) scrollToHash(url.hash)
    return
  }
  if (hooks.ask?.(() => go(to, { replace }), url.pathname)) return

  history[replace ? 'replaceState' : 'pushState'](null, '', next)
  const samePath = url.pathname === route.path
  route.path = url.pathname
  route.search = url.search
  route.hash = url.hash
  if (samePath && url.hash) {
    scrollToHash(url.hash)
  } else if (url.hash) {
    Promise.resolve().then(() => scrollToHash(url.hash))
  }
}

function sync() {
  route.path = location.pathname
  route.search = location.search
  route.hash = location.hash
  if (location.hash) scrollToHash(location.hash)
}

if (typeof window !== 'undefined') {
  window.addEventListener('popstate', () => hooks.ask?.(sync, location.pathname, route.path + route.search + route.hash) || sync())

  window.addEventListener('click', (e) => {
    const a = e.target?.closest?.('a[href^="/"]')
    if (
      !a ||
      e.defaultPrevented ||
      e.button !== 0 ||
      e.metaKey ||
      e.ctrlKey ||
      e.shiftKey ||
      e.altKey ||
      a.target ||
      a.hasAttribute('download')
    ) {
      return
    }
    const href = a.getAttribute('href')
    if (!href || href.startsWith('//')) return
    e.preventDefault()
    go(href)
  })
}
