// The Create ticket rows of the backlog and the board (SPEC 17.5). No markup.
import { api } from './api.js'

/** POST a new ticket without leaving the screen. Answers { ok, row } with a list row, or { ok: false, message? }. */
export async function quickCreate(spaceKey, body) {
  const res = await api.post(`/api/spaces/${encodeURIComponent(spaceKey)}/tickets`, body)
  if (!res.ok) return { ok: false, message: res.status === 0 || res.status >= 500 ? undefined : res.message }
  const { page, ticket } = res.data
  return { ok: true, row: { ...ticket, id: page.id, title: page.title, space_key: spaceKey } }
}
