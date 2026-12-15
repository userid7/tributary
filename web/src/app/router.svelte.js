export const route = $state({
  path: typeof location !== 'undefined' ? location.pathname : '/',
  search: typeof location !== 'undefined' ? location.search : '',
})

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
    if (patParts.length !== pathParts.length) continue

    const params = {}
    let matched = true
    for (let i = 0; i < patParts.length; i++) {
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
  if (next === current && url.pathname === route.path && url.search === route.search) return

  history[replace ? 'replaceState' : 'pushState'](null, '', next)
  route.path = url.pathname
  route.search = url.search
}

if (typeof window !== 'undefined') {
  window.addEventListener('popstate', () => {
    route.path = location.pathname
    route.search = location.search
  })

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
