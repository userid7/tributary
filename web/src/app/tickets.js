// Ticket helpers shared by the list, My tickets and the ticket view (SPEC 17.5). No markup.
import { api } from './api.js'
import { go } from './router.svelte.js'
import { isTypingTarget } from './shortcuts.js'
import { pushToast } from '../ui/toast.svelte.js'

const FILTER_KEYS = ['category', 'status', 'assignee', 'type', 'priority', 'label', 'epic', 'sort', 'order']

// What each sort starts as when `order` is not given (the server's own rule, SPEC 17.5).
export const naturalOrder = { rank: 'asc', key: 'desc', updated: 'desc', priority: 'desc', due: 'asc', points: 'desc' }

export const ticketPath = (spaceKey, number) => `/s/${encodeURIComponent(spaceKey)}/t/${number}`

// A custom field filter is `field:<id>`; the fixed keys come first, then the field ones in the order given.
const keysOf = (o) => [...FILTER_KEYS, ...Object.keys(o).filter((k) => k.startsWith('field:'))]

/** The list filters held in the address: `?assignee=me&type=bug&field:7=prod`. No category means open tickets. */
export function filtersFromSearch(search) {
  const p = new URLSearchParams(search)
  const f = {}
  for (const k of keysOf(Object.fromEntries(p))) if (p.get(k)) f[k] = p.get(k)
  f.category ??= 'open'
  return f
}

/** The address query for the filters; defaults (open, no sort) stay out of it. */
export function searchFromFilters(f) {
  const p = new URLSearchParams()
  for (const k of keysOf(f)) if (f[k] && !(k === 'category' && f[k] === 'open')) p.set(k, f[k])
  const s = p.toString()
  return s ? `?${s}` : ''
}

/** The API query: "all" sends no category; a cursor asks for the next page. */
export function apiQuery(f, cursor) {
  const p = new URLSearchParams()
  for (const k of keysOf(f)) if (f[k] && !(k === 'category' && f[k] === 'all')) p.set(k, f[k])
  if (cursor) p.set('cursor', cursor)
  const s = p.toString()
  return s ? `?${s}` : ''
}

/** True when anything beyond the default (open tickets) narrows the list. */
export const isFiltered = (f) => keysOf(f).some((k) => k !== 'sort' && k !== 'order' && f[k] && !(k === 'category' && f[k] === 'open'))

/** Header click: the same column flips the direction, a new one starts at its natural order. */
export function nextSort(f, key, fallback = 'rank') {
  const sort = f.sort ?? fallback
  if (sort !== key) return { ...f, sort: key, order: undefined }
  const order = f.order ?? naturalOrder[sort]
  return { ...f, sort: key, order: order === 'asc' ? 'desc' : 'asc' }
}

/** `c` opens the create dialog on ticket screens, unless the person is typing or a dialog is open. */
export function watchCreateKey(open) {
  const onKey = (e) => {
    if (e.key !== 'c' || e.ctrlKey || e.metaKey || e.altKey || e.shiftKey) return
    if (isTypingTarget(e.target) || isTypingTarget(document.activeElement)) return
    if (document.querySelector('[role="dialog"][aria-modal="true"]')) return
    e.preventDefault()
    open()
  }
  window.addEventListener('keydown', onKey)
  return () => window.removeEventListener('keydown', onKey)
}

/**
 * POST a new ticket; on success a toast names it and the ticket opens. With `stay(data, strings)` the
 * caller stays where it is and says so itself. Answers { ok, message? }.
 */
export async function createTicket(spaceKey, body, stay = undefined) {
  const res = await api.post(`/api/spaces/${encodeURIComponent(spaceKey)}/tickets`, body)
  if (!res.ok) return { ok: false, message: res.status === 0 || res.status >= 500 ? undefined : res.message }
  const { ticket } = res.data
  const { create } = await import('./strings/ticketCreate.js')
  if (stay) stay(res.data, create) // not awaited: the dialog closes first
  else {
    pushToast({ message: create.created(ticket.key) })
    go(ticketPath(spaceKey, ticket.number))
  }
  return { ok: true }
}
