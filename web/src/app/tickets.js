// Ticket helpers shared by the list, My tickets and the ticket view (SPEC 17.5). No markup.

const FILTER_KEYS = ['category', 'status', 'assignee', 'type', 'priority', 'label', 'sort', 'order']

// What each sort starts as when `order` is not given (the server's own rule, SPEC 17.5).
export const naturalOrder = { rank: 'asc', key: 'desc', updated: 'desc', priority: 'desc', due: 'asc', points: 'desc' }

export const ticketPath = (spaceKey, number) => `/s/${encodeURIComponent(spaceKey)}/t/${number}`

/** The list filters held in the address: `?assignee=me&type=bug`. No category means open tickets. */
export function filtersFromSearch(search) {
  const p = new URLSearchParams(search)
  const f = {}
  for (const k of FILTER_KEYS) if (p.get(k)) f[k] = p.get(k)
  f.category ??= 'open'
  return f
}

/** The address query for the filters; defaults (open, no sort) stay out of it. */
export function searchFromFilters(f) {
  const p = new URLSearchParams()
  for (const k of FILTER_KEYS) if (f[k] && !(k === 'category' && f[k] === 'open')) p.set(k, f[k])
  const s = p.toString()
  return s ? `?${s}` : ''
}

/** The API query: "all" sends no category; a cursor asks for the next page. */
export function apiQuery(f, cursor) {
  const p = new URLSearchParams()
  for (const k of FILTER_KEYS) if (f[k] && !(k === 'category' && f[k] === 'all')) p.set(k, f[k])
  if (cursor) p.set('cursor', cursor)
  const s = p.toString()
  return s ? `?${s}` : ''
}

/** True when anything beyond the default (open tickets) narrows the list. */
export const isFiltered = (f) => FILTER_KEYS.some((k) => k !== 'sort' && k !== 'order' && f[k] && !(k === 'category' && f[k] === 'open'))

/** Header click: the same column flips the direction, a new one starts at its natural order. */
export function nextSort(f, key, fallback = 'rank') {
  const sort = f.sort ?? fallback
  if (sort !== key) return { ...f, sort: key, order: undefined }
  const order = f.order ?? naturalOrder[sort]
  return { ...f, sort: key, order: order === 'asc' ? 'desc' : 'asc' }
}
