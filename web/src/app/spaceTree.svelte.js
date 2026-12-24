import { api } from './api.js'
import { session } from './session.svelte.js'

const cache = $state({})
const infoCache = $state({})
const inflight = new Map()
let epoch = 0
let lastUser = null

function syncUser() {
  const current = session.user?.username ?? null
  if (current !== lastUser) {
    lastUser = current
    clearTreeCache()
  }
}

export function nestPages(spaceKey, nodes) {
  if (!nodes?.length) return []
  const prefix = `/s/${encodeURIComponent(spaceKey)}/p/`
  const byId = new Map()
  for (const n of nodes) {
    byId.set(n.id, {
      id: n.id,
      parent_id: n.parent_id ?? null,
      position: n.position ?? 0,
      label: n.title,
      href: `${prefix}${n.id}-${n.slug}`,
      children: [],
    })
  }
  const roots = []
  for (const item of byId.values()) {
    if (item.parent_id !== null && item.parent_id !== item.id && byId.has(item.parent_id)) {
      byId.get(item.parent_id).children.push(item)
    } else {
      roots.push(item)
    }
  }
  const sortLevel = (list) => {
    list.sort((a, b) => a.position - b.position || a.id - b.id)
    return list.map(({ id, label, href, children }) =>
      children.length > 0 ? { id, label, href, children: sortLevel(children) } : { id, label, href },
    )
  }
  return sortLevel(roots)
}

export function ancestorsOf(nodes, pageId) {
  if (pageId === undefined || pageId === null || !nodes?.length) return []
  const parentById = new Map()
  for (const n of nodes) {
    parentById.set(String(n.id), n.parent_id ?? null)
  }
  const out = []
  const seen = new Set([String(pageId)])
  let cur = parentById.get(String(pageId))
  while (cur !== undefined && cur !== null && !seen.has(String(cur))) {
    seen.add(String(cur))
    out.push(cur)
    cur = parentById.get(String(cur))
  }
  out.reverse()
  return out
}

export function topLevelPages(nodes) {
  if (!nodes?.length) return []
  const counts = new Map()
  for (const n of nodes) {
    if (n.parent_id !== null && n.parent_id !== undefined) {
      counts.set(n.parent_id, (counts.get(n.parent_id) ?? 0) + 1)
    }
  }
  return nodes
    .filter((n) => n.parent_id === null || n.parent_id === undefined)
    .map((n) => ({
      id: n.id,
      title: n.title,
      slug: n.slug,
      childCount: counts.get(n.id) ?? 0,
    }))
}

export function treeState(key) {
  syncUser()
  return cache[key] ?? { status: 'loading', pages: [] }
}

export async function loadTree(key, { force = false } = {}) {
  syncUser()
  if (!key) return { status: 'missing', pages: [] }
  if (!force && cache[key]?.status === 'ready') return cache[key]
  if (!force && inflight.has(key)) return inflight.get(key)

  const myEpoch = epoch
  cache[key] = { status: 'loading', pages: cache[key]?.pages ?? [] }
  const promise = api
    .get(`/api/spaces/${encodeURIComponent(key)}/tree`)
    .then((res) => {
      if (epoch !== myEpoch) return cache[key] ?? { status: 'loading', pages: [] }
      if (res.ok) {
        cache[key] = { status: 'ready', pages: res.data.pages ?? [] }
      } else if (res.status === 404) {
        cache[key] = { status: 'missing', pages: [] }
      } else {
        cache[key] = { status: 'error', pages: [] }
      }
      return cache[key]
    })
    .finally(() => {
      if (inflight.get(key) === promise) inflight.delete(key)
    })

  inflight.set(key, promise)
  return promise
}

export function refreshTree(key) {
  return loadTree(key, { force: true })
}

export function invalidateTree(key) {
  epoch += 1
  delete cache[key]
  inflight.delete(key)
}

// The space's name, your role and its page count for the sidebar header (one GET per space, then cached).
export function spaceInfo(key) {
  syncUser()
  return infoCache[key]
}

/** The sidebar shows the Tickets section as soon as an admin turns tickets on. */
export function markTicketsOn(key) {
  if (infoCache[key]) infoCache[key] = { ...infoCache[key], tickets_enabled: true }
}

const infoInflight = new Map() // the sidebar and the tab title ask for the same space at once: one GET

export function loadSpaceInfo(key) {
  if (!key || infoCache[key]) return
  if (infoInflight.has(key)) return infoInflight.get(key)
  const p = api
    .get(`/api/spaces/${encodeURIComponent(key)}`)
    .then((res) => {
      if (res.ok && res.data?.space) infoCache[key] = res.data.space
    })
    .finally(() => infoInflight.delete(key))
  infoInflight.set(key, p)
  return p
}

export function clearTreeCache() {
  epoch += 1
  for (const k of Object.keys(infoCache)) delete infoCache[k]
  infoInflight.clear()
  for (const k of Object.keys(cache)) {
    delete cache[k]
  }
  inflight.clear()
}
