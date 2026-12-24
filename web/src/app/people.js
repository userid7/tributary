// The people lookup behind the people picker (SPEC section 15): anyone signed in, any active user.
import { api } from './api.js'

const ROWS = 8

/** People whose name or username contains `query`. Answers { ok, people }. */
export async function searchPeople(query) {
  const res = await api.get(`/api/people?q=${encodeURIComponent(query)}&limit=${ROWS}`)
  return res.ok ? { ok: true, people: res.data.people ?? [] } : { ok: false, people: [] }
}
