// Data helpers for the board, backlog and sprint report (SPEC 17.1, 17.5, 17.6b). No markup.
import { api } from './api.js'

export const spaceApi = (key) => `/api/spaces/${encodeURIComponent(key)}`
const MAX_PAGES = 5 // 5 pages of 200: a board past 1,000 cards says so and asks for a filter

/** A ticket's whole answer set: pages of 200 until none are left. Answers { ok, tickets, truncated, message?, cause? }.
 * `category: 'all'` means no category (the server has no such value). `cause` is the server's own words for any 4xx. */
export async function fetchTickets(key, query) {
  const tickets = []
  let cursor = null
  for (let page = 0; page < MAX_PAGES; page++) {
    const p = new URLSearchParams(query)
    if (p.get('category') === 'all') p.delete('category')
    p.set('limit', '200')
    if (cursor) p.set('cursor', cursor)
    const res = await api.get(`${spaceApi(key)}/tickets?${p}`)
    if (!res.ok) {
      const client = res.status >= 400 && res.status < 500
      return { ok: false, message: res.status === 422 || res.status === 400 ? res.message : '', cause: client ? res.message : '' }
    }
    tickets.push(...res.data.tickets)
    cursor = res.data.next_cursor
    if (!cursor) return { ok: true, tickets, truncated: false }
  }
  return { ok: true, tickets, truncated: true }
}

/** The space, whether tickets are on, the statuses and the sprints. status: ready, missing or error. */
export async function loadTicketSpace(key) {
  const base = spaceApi(key)
  const [sres, tres] = await Promise.all([api.get(base), api.get(`${base}/tickets/settings`)])
  if (!sres.ok) return { status: sres.status === 404 ? 'missing' : 'error' }
  if (!tres.ok) return { status: 'error' }
  const out = { status: 'ready', space: sres.data.space, enabled: tres.data.enabled, statuses: [], sprints: [] }
  if (!out.enabled) return out
  const [st, sp] = await Promise.all([api.get(`${base}/ticket-statuses`), api.get(`${base}/sprints`)])
  if (!st.ok || !sp.ok) return { status: 'error' }
  out.statuses = st.data.statuses
  out.sprints = sortSprints(sp.data.sprints)
  return out
}

const ORDER = { active: 0, planned: 1, closed: 2 }
/** Active first, then planned by start date and id, then closed. */
export function sortSprints(list) {
  return [...list].sort((a, b) => ORDER[a.state] - ORDER[b.state] || (a.starts_on ?? '9').localeCompare(b.starts_on ?? '9') || a.id - b.id)
}

export const activeSprint = (sprints) => sprints.find((s) => s.state === 'active') ?? null
export const canEditRole = (space) => space?.role === 'admin' || space?.role === 'editor'

/** The body of POST .../tickets/{n}/move for dropping `ticket` at `index` among the cards of `status` that are not it. */
export function moveBody(tickets, ticket, statusId, index) {
  const col = tickets.filter((t) => t.status.id === statusId && t.id !== ticket.id)
  const at = index === null ? col.length : Math.min(index, col.length)
  const body = { status_id: statusId }
  if (col[at - 1]) body.after = col[at - 1].key
  if (col[at]) body.before = col[at].key
  return body
}

/** The list with `ticket` moved to `index` among the other cards of `status` (null: the bottom). */
export function applyMove(tickets, ticket, status, index) {
  const rest = tickets.filter((t) => t.id !== ticket.id)
  const col = rest.filter((t) => t.status.id === status.id)
  const at = index === null || index >= col.length ? (col.length ? rest.indexOf(col.at(-1)) + 1 : rest.length) : rest.indexOf(col[index])
  const next = { ...ticket, status: { id: status.id, name: status.name, category: status.category } }
  return [...rest.slice(0, at), next, ...rest.slice(at)]
}

/** Where a card menu choice lands: Move up, Move down or Move to <status> as [statusId, index]. */
export function menuTarget(tickets, ticket, action, statusId) {
  if (action === 'status') return [statusId, null]
  const col = tickets.filter((t) => t.status.id === ticket.status.id)
  const i = col.findIndex((t) => t.id === ticket.id)
  return [ticket.status.id, action === 'up' ? i - 1 : i + 1]
}

/** Tickets, points and done of a list of tickets (the backlog boxes; the server's totals count the same way). */
export function totalsOf(tickets) {
  const t = { tickets: tickets.length, done_tickets: 0, points: 0, done_points: 0 }
  for (const x of tickets) {
    const p = x.points ?? 0
    t.points += p
    if (x.status.category === 'done') {
      t.done_tickets++
      t.done_points += p
    }
  }
  t.points = Math.round(t.points * 10) / 10
  t.done_points = Math.round(t.done_points * 10) / 10
  return t
}

// "Dec 14 to Dec 25, 2026": dates are plain YYYY-MM-DD, read as calendar days (no time zone shift).
const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec']
export const shortDay = (iso) => `${MONTHS[Number(iso.slice(5, 7)) - 1]} ${Number(iso.slice(8, 10))}`
export const longDay = (iso) => `${shortDay(iso)}, ${iso.slice(0, 4)}`
export function dateRange(s, e) {
  if (!s || !e) return null
  return s.slice(0, 4) === e.slice(0, 4) ? `${shortDay(s)} to ${longDay(e)}` : `${longDay(s)} to ${longDay(e)}`
}
const pad = (n) => String(n).padStart(2, '0')
/** The calendar day `plus` days from today as YYYY-MM-DD, in the browser's time zone (not UTC). */
export function localDay(plus = 0) {
  const d = new Date()
  d.setDate(d.getDate() + plus)
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`
}
export const today = () => localDay()
/** Whole days from today to the end date (0 on the last day, negative once it has passed). */
export const daysLeft = (end) => Math.round((Date.parse(`${end}T00:00:00Z`) - Date.parse(`${today()}T00:00:00Z`)) / 86400000)
