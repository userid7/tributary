// What the epic, sprint and custom field parts read from the API (SPEC 17.5), and the epic progress sum.
import { api } from './api.js'

const base = (spaceKey) => `/api/spaces/${encodeURIComponent(spaceKey)}`

/** Every row of a ticket list query, following the cursor. Answers { ok, rows }. */
export async function listAll(spaceKey, query) {
  const rows = []
  let cursor = ''
  do {
    const res = await api.get(`${base(spaceKey)}/tickets?${query}&limit=200${cursor ? `&cursor=${encodeURIComponent(cursor)}` : ''}`)
    if (!res.ok) return { ok: false, rows: [] }
    rows.push(...(res.data.tickets ?? []))
    cursor = res.data.next_cursor ?? ''
  } while (cursor)
  return { ok: true, rows }
}

export const fetchEpics = (spaceKey) => listAll(spaceKey, 'type=epic&sort=key&order=asc')

/** The tickets of one epic (there is no progress route; the sum is made from these rows). */
export const fetchChildren = (spaceKey, epicKey) => listAll(spaceKey, `epic=${encodeURIComponent(epicKey)}`)

/** Planned and active sprints, the ones a ticket can be put in. */
export async function fetchSprints(spaceKey) {
  const res = await api.get(`${base(spaceKey)}/sprints`)
  return res.ok ? { ok: true, rows: (res.data.sprints ?? []).filter((s) => s.state !== 'closed') } : { ok: false, rows: [] }
}

export async function fetchFields(spaceKey) {
  const res = await api.get(`${base(spaceKey)}/ticket-fields`)
  return res.ok ? { ok: true, rows: res.data.fields ?? [] } : { ok: false, rows: [] }
}

/** Done over all, by count and by points. */
export function progress(rows) {
  const done = rows.filter((r) => r.status.category === 'done')
  const sum = (list) => list.reduce((n, r) => n + (r.points ?? 0), 0)
  return { total: rows.length, done: done.length, points: sum(rows), donePoints: sum(done) }
}
